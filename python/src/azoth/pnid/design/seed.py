"""Seed a design model from an azoth process flowsheet.

    python -m azoth.pnid.design seed flowsheet.toml -o model.design.toml

The flowsheet carries process topology: units, connections, recycles and the
editor layout. The seed turns that topology into design equipment and lines on
one sheet, using the palette mapping in ``specs/pnid/unit_ops.toml`` for the
equipment kind and tag family. Everything it creates is marked
``status = "derived"`` with ``origin = "flowsheet:<id>"``. It does not invent
instruments, control loops or interlocks: a control philosophy is an engineer's
decision, so a flowsheet's declared instruments are reported as skipped rather
than turned into a design.

What the flowsheet does not carry - line size, service, piping class, fluid
phase and hazards, design pressure and temperature - is left as a hold for the
engineer to complete; the seed uses the profile's first service and class so
the document validates.
"""

from __future__ import annotations

import re
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from .model import Equipment, Fluid, Item, Line, Nozzle, PidModel, Sheet, to_toml
from .profile import Profile

#: Palette ids that are real process equipment, with the design kind and optional symbol.
EQUIPMENT_KINDS: dict[str, tuple[str, str | None]] = {
    "unit_ops.absorption_column": ("column", None),
    "unit_ops.compressor": ("compressor", None),
    "unit_ops.cooler": ("exchanger", None),
    "unit_ops.distillation_column": ("column", None),
    "unit_ops.ejector": ("other", "equipment/ejector"),
    "unit_ops.expander": ("turbine", None),
    "unit_ops.filter": ("filter", None),
    "unit_ops.flare": ("other", "equipment/flare-elevated"),
    "unit_ops.gas_scrubber": ("scrubber", None),
    "unit_ops.gibbs_reactor": ("reactor", None),
    "unit_ops.heater": ("heater", None),
    "unit_ops.heat_exchanger": ("exchanger", None),
    "unit_ops.map_turbo_expander_compressor": ("compressor", None),
    "unit_ops.mercury_removal_bed": ("other", "equipment/vessel-vertical"),
    "unit_ops.packed_column": ("column", None),
    "unit_ops.plug_flow_reactor": ("reactor", None),
    "unit_ops.pump": ("pump-centrifugal", None),
    "unit_ops.rate_based_packed_column": ("column", None),
    "unit_ops.separator": ("drum", None),
    "unit_ops.shortcut_distillation_column": ("column", None),
    "unit_ops.simple_absorber": ("column", None),
    "unit_ops.simple_teg_absorber": ("column", None),
    "unit_ops.stirred_tank_reactor": ("reactor", None),
    "unit_ops.stripping_column": ("column", None),
    "unit_ops.tank": ("tank", None),
    "unit_ops.three_phase_separator": ("drum", None),
    "unit_ops.turbo_expander_compressor": ("compressor", None),
}

#: Palette ids that only route streams: a junction is contracted into tees and
#: valves on the lines rather than placed as equipment.
JUNCTIONS = {
    "unit_ops.component_splitter": "splitter",
    "unit_ops.manifold": "manifold",
    "unit_ops.mixer": "mixer",
    "unit_ops.pipe": "pipe",
    "unit_ops.splitter": "splitter",
    "unit_ops.throttling_valve": "valve",
}

#: Flowsheet port names -> the design nozzle names the practice rules look for.
PORT_ALIASES = {
    "unit_ops.pump": {"inlet": "suction", "outlet": "discharge"},
    "unit_ops.compressor": {"inlet": "suction", "outlet": "discharge"},
    "unit_ops.turbo_expander_compressor": {"inlet": "suction", "outlet": "discharge"},
    "unit_ops.map_turbo_expander_compressor": {"inlet": "suction", "outlet": "discharge"},
}

#: Design equipment kind -> native symbol key used for its tag family.
KIND_SYMBOL = {
    "column": "ProcessColumn",
    "compressor": "CentrifugalCompressor",
    "exchanger": "TubularHeatExchanger",
    "filter": "LiquidFilter",
    "heater": "Furnace",
    "pump-centrifugal": "CentrifugalPump",
    "reactor": "PressureVessel",
    "scrubber": "ScrubbingSeparator",
    "tank": "Tank",
    "turbine": "SteamTurbine",
    "drum": "GravitationalSeparator",
    "other": "PressureVessel",
}


@dataclass
class SeedReport:
    """What the seed derived and what it left for the engineer."""

    equipment: int = 0
    lines: int = 0
    junctions: int = 0
    skipped_instruments: list[str] = field(default_factory=list)
    skipped_signals: int = 0
    unmapped_units: list[str] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)


def _split_endpoint(endpoint: str) -> tuple[str | None, str | None, int | None]:
    """Parse ``instance.port[index]`` or a bare boundary name."""
    if "." not in endpoint:
        return None, endpoint, None
    instance, rest = endpoint.split(".", 1)
    match = re.fullmatch(r"(.+?)\[(\d+)\]", rest)
    if match:
        return instance, match.group(1), int(match.group(2))
    return instance, rest, None


def _port_key(port: str, index: int | None) -> str:
    return port if index is None else f"{port}_{index}"


def _native_tag_letters() -> dict[str, str]:
    from . import data

    document = tomllib.loads(data.path("native_symbols.toml").read_text(encoding="utf-8"))
    return {row["key"]: row["tag_letter"] for row in document["symbol"] if row.get("tag_letter")}


def _layout_positions(flowsheet: dict[str, Any]) -> dict[str, tuple[float, float]]:
    out: dict[str, tuple[float, float]] = {}
    layout = flowsheet.get("layout") or {}
    for group in ("instances", "inputs", "products"):
        for name, point in (layout.get(group) or {}).items():
            if isinstance(point, list) and len(point) == 2:
                out[name] = (float(point[0]), float(point[1]))
    return out


class _Seed:
    def __init__(self, flowsheet: dict[str, Any], profile: Profile, sheet: str | None):
        self.f = flowsheet
        self.profile = profile
        self.report = SeedReport()
        self.equipment: dict[str, Equipment] = {}
        self.units: dict[str, str] = {}
        self.junction_unit: dict[str, str] = {}
        self.ports_used: dict[str, list[str]] = {}
        self.tags: dict[str, str] = {}
        self.letters = _native_tag_letters()
        self.used_letters: dict[str, int] = {}
        self.service = "P" if "P" in profile.services else sorted(profile.services)[0]
        specs = sorted(profile.specs)
        self.spec = specs[0] if specs else "A1A"
        self.sheet_no = sheet or "P&ID-101"

    def _unit_name(self, unit: str) -> str:
        return unit.removeprefix("unit_ops.").replace("_", " ").title()

    def _next_tag(self, kind: str, symbol: str | None = None) -> str:
        letter = self.letters.get(symbol or "") if symbol else None
        if not letter:
            letter = self.letters.get(KIND_SYMBOL.get(kind, "PressureVessel"), "X")
        number = self.used_letters.get(letter, 100) + 1
        self.used_letters[letter] = number
        return f"{letter}-{number}"

    def _add_equipment(self, instance: dict[str, Any], position: tuple[float, float]) -> None:
        inst = str(instance["id"])
        unit = str(instance["unit"])
        if unit not in EQUIPMENT_KINDS:
            self.report.unmapped_units.append(f"{inst} ({unit})")
            return
        self.units[inst] = unit
        kind, symbol = EQUIPMENT_KINDS[unit]
        tag = self._next_tag(kind, KIND_SYMBOL.get(kind) if symbol is None else None)
        self.tags[inst] = tag
        self.equipment[inst] = Equipment(
            tag=tag,
            kind=kind,
            symbol=symbol,
            name=self._unit_name(unit),
            sheet=self.sheet_no,
            at=position,
            origin=f"flowsheet:{inst}",
            status="derived",
        )
        self.report.equipment += 1

    def _instance_of(self, endpoint: str) -> str | None:
        return _split_endpoint(endpoint)[0]

    def _nozzle_id(self, instance: str, port: str | None, index: int | None) -> str:
        raw = port or ""
        base = raw
        suffix = ""
        if index is not None:
            suffix = f"_{index}"
        alias = PORT_ALIASES.get(self.units.get(instance, ""), {}).get(raw, base)
        return f"{alias}{suffix}"

    def _design_endpoint(self, endpoint: str) -> str:
        if endpoint.startswith("tee:"):
            return endpoint
        instance, port, index = _split_endpoint(endpoint)
        if instance is None or instance not in self.tags:
            return f"bl:{port}"
        return f"{self.tags[instance]}:{self._nozzle_id(instance, port, index)}"

    def _add_nozzles(self) -> None:
        for inst, equipment in self.equipment.items():
            seen: set[str] = set()
            for port in self.ports_used.get(inst, []):
                if port in seen:
                    continue
                seen.add(port)
                equipment.nozzles.append(
                    Nozzle(
                        id=port,
                        service=re.sub(r"_\d+$", "", port),
                        origin=f"flowsheet:{inst}:{port}",
                        status="derived",
                    )
                )

    def _edges(self) -> list[dict[str, Any]]:
        edges: list[dict[str, Any]] = []
        for connection in self.f.get("connections", []):
            edges.append(
                {
                    "from": connection["from"],
                    "to": connection["to"],
                    "line": connection.get("line"),
                    "items": [],
                    "origin": f"flowsheet:{connection['from']}->{connection['to']}",
                }
            )
        for recycle in self.f.get("recycles", []):
            edges.append(
                {
                    "from": recycle["from"],
                    "to": recycle["to"],
                    "line": recycle.get("stream"),
                    "items": [],
                    "origin": f"flowsheet:recycle:{recycle.get('stream', '')}",
                }
            )
        return edges

    def _contract(self, edges: list[dict[str, Any]]) -> list[dict[str, Any]]:
        """Contract junction instances into tees and inline valves."""
        for _ in range(64):
            changed = False
            for junction, unit in self.junction_unit.items():
                incoming = [e for e in edges if self._instance_of(e["to"]) == junction]
                outgoing = [e for e in edges if self._instance_of(e["from"]) == junction]
                if not incoming and not outgoing:
                    continue
                if unit in ("pipe", "valve") and len(incoming) == 1 and len(outgoing) == 1:
                    edge_in, edge_out = incoming[0], outgoing[0]
                    edge_in["to"] = edge_out["to"]
                    if edge_out.get("line") and not edge_in.get("line"):
                        edge_in["line"] = edge_out["line"]
                    if unit == "valve":
                        tag = self._next_tag("pump-centrifugal", "GlobeValve")
                        edge_in["items"].append(
                            Item(
                                kind="valve",
                                type="globe",
                                tag=tag,
                                origin=f"flowsheet:{junction}",
                                status="derived",
                            )
                        )
                    edges.remove(edge_out)
                    changed = True
                    break
                if unit in ("mixer", "splitter", "manifold") and incoming and outgoing:
                    primary = incoming[0]
                    primary_out = outgoing[0]
                    counter = 0
                    for edge in incoming[1:]:
                        counter += 1
                        tee = f"{junction}-T{counter}"
                        primary["items"].append(
                            Item(
                                kind="tee",
                                id=tee,
                                origin=f"flowsheet:{junction}",
                                status="derived",
                            )
                        )
                        edge["to"] = f"tee:{tee}"
                    for edge in outgoing[1:]:
                        counter += 1
                        tee = f"{junction}-T{counter}"
                        primary["items"].append(
                            Item(
                                kind="tee",
                                id=tee,
                                origin=f"flowsheet:{junction}",
                                status="derived",
                            )
                        )
                        edge["from"] = f"tee:{tee}"
                    primary["to"] = primary_out["to"]
                    if primary_out.get("line") and not primary.get("line"):
                        primary["line"] = primary_out["line"]
                    edges.remove(primary_out)
                    changed = True
                    break
            if not changed:
                break
        else:
            self.report.notes.append("junction contraction hit its step limit")
        return edges

    def build(self) -> PidModel:
        flowsheet_name = str(self.f.get("name") or "Flowsheet")
        raw_instances = self.f.get("instances", [])
        positions = _layout_positions(self.f)
        for instance in raw_instances:
            unit = str(instance["unit"])
            if unit in JUNCTIONS:
                self.junction_unit[str(instance["id"])] = JUNCTIONS[unit]
                self.report.junctions += 1
        equipment_instances = [i for i in raw_instances if i["unit"] in EQUIPMENT_KINDS]
        for instance in raw_instances:
            if instance["unit"] not in EQUIPMENT_KINDS and instance["unit"] not in JUNCTIONS:
                self.report.unmapped_units.append(f"{instance['id']} ({instance['unit']})")
        if not positions:
            for index, instance in enumerate(equipment_instances):
                positions[str(instance["id"])] = (float(200 + 250 * index), 300.0)
        xs = [p[0] for p in positions.values()] or [0.0]
        ys = [p[1] for p in positions.values()] or [0.0]
        min_x, max_x = min(xs), max(xs)
        min_y, max_y = min(ys), max(ys)
        span_x = max(max_x - min_x, 1.0)
        span_y = max(max_y - min_y, 1.0)
        sheet_w, sheet_h = 3400.0, 2200.0
        left, right, top, bottom = 220.0, sheet_w - 220.0, sheet_h - 260.0, 260.0
        scale = min((right - left) / span_x, (top - bottom) / span_y, 3.0)
        for instance in equipment_instances:
            inst = str(instance["id"])
            px, py = positions.get(inst, (min_x, min_y))
            self._add_equipment(
                instance,
                (round(left + (px - min_x) * scale, 1), round(top - (py - min_y) * scale, 1)),
            )
        # Record every equipment port named by a connection or recycle.
        for group in ("connections", "recycles"):
            for edge in self.f.get(group, []):
                for endpoint in (edge["from"], edge["to"]):
                    inst, port, index = _split_endpoint(endpoint)
                    if inst in self.equipment and port:
                        self.ports_used.setdefault(inst, []).append(
                            self._nozzle_id(inst, port, index)
                        )
        edges = self._contract(self._edges())
        lines: list[Line] = []
        used_seq: set[str] = set()
        for number, edge in enumerate(edges, 1):
            if (
                self._instance_of(edge["from"]) in self.junction_unit
                or self._instance_of(edge["to"]) in self.junction_unit
            ):
                self.report.notes.append(
                    f"unresolved junction endpoint in {edge['from']} -> {edge['to']}"
                )
                continue
            seq = str(edge.get("line") or f"{1001 + len(lines)}")
            if seq in used_seq:
                seq = f"{seq}-{number}"
            used_seq.add(seq)
            lines.append(
                Line(
                    seq=seq,
                    size=1.0,
                    service=self.service,
                    spec=self.spec,
                    fluid="PROCESS",
                    from_=self._design_endpoint(str(edge["from"])),
                    to=self._design_endpoint(str(edge["to"])),
                    items=list(edge.get("items") or []),
                    sheet=self.sheet_no,
                    notes=[
                        "seeded placeholder values: size, service, piping class, fluid and phase "
                        "must be completed by the engineer"
                    ],
                    origin=str(edge.get("origin") or "flowsheet:line"),
                    status="derived",
                )
            )
        self._add_nozzles()
        self.report.lines = len(lines)
        self.report.skipped_instruments = [
            str(inst.get("id") or inst.get("tag")) for inst in self.f.get("instruments", [])
        ]
        self.report.skipped_signals = len(self.f.get("signals", []))
        holds = [
            "Seeded from the flowsheet: line sizes, services, piping classes, fluid phase "
            "and hazards, and design pressure/temperature are placeholders to complete."
        ]
        if self.report.skipped_instruments or self.report.skipped_signals:
            holds.append(
                "Flowsheet instruments/signals were not seeded; add the control philosophy "
                "explicitly (the seed never invents one)."
            )
        if self.report.unmapped_units:
            holds.append("Unmapped palette units: " + ", ".join(self.report.unmapped_units))
        return PidModel(
            project=flowsheet_name,
            title=flowsheet_name,
            profile=self.profile.name,
            fluids=[
                Fluid(
                    id="PROCESS",
                    name="Process fluid (from flowsheet; confirm phase and hazards)",
                    phase="liquid",
                )
            ],
            equipment=list(self.equipment.values()),
            lines=lines,
            sheets=[Sheet(number=self.sheet_no, title=flowsheet_name)],
            holds=holds,
        )


def seed_model(
    path: str | Path, profile: Profile | None = None, sheet: str | None = None
) -> tuple[PidModel, SeedReport]:
    """Seed a design model from a flowsheet TOML."""
    flowsheet = tomllib.loads(Path(path).read_text(encoding="utf-8"))
    if "instances" not in flowsheet:
        raise ValueError(f"{path}: not an azoth flowsheet (no [[instances]])")
    profile = profile or Profile.load()
    runner = _Seed(flowsheet, profile, sheet)
    model = runner.build()
    return model, runner.report


def seed_toml(
    path: str | Path, profile: Profile | None = None, sheet: str | None = None
) -> tuple[str, SeedReport]:
    model, report = seed_model(path, profile, sheet)
    return to_toml(model), report
