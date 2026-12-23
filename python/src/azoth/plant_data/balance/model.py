"""The balance model: everything the calculation needs, in one reviewable TOML file.

``draft_model`` builds a first version automatically from the knowledge graph, the
tag dictionary and the list of tags actually present in the data. What it cannot
know (vessel geometry, density relations, which boundary is a utility, meter
accuracy when the meter type is not on the drawing) is left as ``"TODO: ..."``
strings for Claude to fill from the process description and confirm with the
user. ``check_model`` refuses to run while any TODO remains.

The full schema and its provenance are documented in ``azoth.plant_data.provenance`` and ``docs/src/architecture/plant-data.md``.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path
from typing import Any

from azoth._toml import dumps as _toml_dumps

from .data import TagInfo
from .kg import Graph, Stream, extract_streams, level_instruments
from .units import quantity_of

__all__ = [
    "METER_DEFAULTS",
    "TODO",
    "check_model",
    "draft_model",
    "load_model",
    "map_tag",
    "save_model",
]

TODO = "TODO"

#: Default stated accuracy (95 % confidence) by meter type, % of reading.
METER_DEFAULTS = {
    "coriolis": 0.15,
    "magnetic": 0.5,
    "mag": 0.5,
    "vortex": 1.0,
    "ultrasonic": 1.0,
    "turbine": 0.5,
    "positive displacement": 0.3,
    "orifice": 1.5,
    "dp": 1.5,
    "venturi": 1.0,
    "thermal": 1.5,
    "variable area": 3.0,
    "rotameter": 3.0,
    "weigh": 0.5,
    "unknown": 2.0,
}
#: Default stated accuracy of a density measurement, kg/m3.
DENSITY_DEFAULTS = {"densitometer": 1.0, "coriolis": 1.0, "correlation": 3.0, "fixed": 5.0}


_NOT_MEASUREMENT = re.compile(r"[._](SP|OP|OUT|MODE|MD|CV|SPT|AUTO|MAN|ALM|STS)$", re.I)


def _norm(tag: str) -> str:
    return re.sub(r"[^A-Z0-9]", "", tag.upper())


def map_tag(kg_tag: str, readouts: list[str], data_tags: set[str]) -> list[str]:
    """Historian tags that carry a drawing instrument's reading, best first.

    A field transmitter (FT-201) usually reaches the historian through the DCS
    function it feeds (FIC-201.PV, FI-203) rather than under its own tag, so the
    readouts from the graph's signal lines are tried before fuzzy matching.
    """
    cands = []
    for t in [kg_tag, *list(readouts)]:
        for suffix in ("", ".PV", ".pv", "_PV", ".MEAS", ".VAL", ".OUT_VAL"):
            if t + suffix in data_tags:
                cands.append(t + suffix)
    if not cands:
        key = _norm(kg_tag)
        num = re.sub(r"^[A-Z]+", "", key)
        letters = re.match(r"^[A-Z]+", key)
        first = letters.group(0)[0] if letters else ""
        for d in sorted(data_tags):
            nd = _norm(d)
            if nd.startswith(key) or (
                num
                and first
                and nd.startswith(first)
                and num in nd
                and re.sub(r"^[A-Z]+", "", nd).startswith(num)
            ):
                cands.append(d)
    # a setpoint, output or mode tag never carries the measurement
    cands = [c for c in cands if not _NOT_MEASUREMENT.search(c)]
    seen, out = set(), []
    for c in sorted(cands, key=lambda c: 0 if c.upper().endswith(".PV") or "." not in c else 1):
        if c not in seen:
            seen.add(c)
            out.append(c)
    return out


def _meter_type(text: str) -> str | None:
    t = (text or "").lower()
    for k in (
        "coriolis",
        "magnetic",
        "vortex",
        "ultrasonic",
        "turbine",
        "orifice",
        "venturi",
        "thermal",
        "rotameter",
        "variable area",
        "positive displacement",
    ):
        if k in t:
            return k
    if re.search(r"\bmag\b", t):
        return "magnetic"
    return None


def _component_name(desc: str) -> str:
    """Guess the component an analyzer measures from its description."""
    m = re.search(r"\b([A-Z][a-z]?[A-Z0-9][A-Za-z0-9]*|[A-Z]{2,}[a-z]*)\b", desc or "")
    return m.group(1) if m else "TODO: component name"


def _measurements(stream: Stream, g: Graph, tags: dict[str, TagInfo], data_tags: set[str]):
    """Historian tags on a stream, grouped by the quantity they measure."""
    found = {
        "mass_flow": [],
        "volume_flow": [],
        "density": [],
        "fraction": [],
        "temperature": [],
        "other": [],
    }
    for inst in stream.instruments:
        node = g.nodes.get(inst, {})
        for t in map_tag(node.get("tag") or inst, stream.readouts.get(inst, []), data_tags):
            info = tags.get(t)
            q = quantity_of(info.units) if info else None
            if (
                q == "percent"
                and info
                and re.search(r"wt|conc|purity|assay|brix", info.description, re.I)
            ):
                q = "fraction"
            entry = {
                "tag": t,
                "units": info.units if info else "",
                "from_kg": inst,
                "description": info.description if info else "",
                "kg_name": node.get("name") or "",
            }
            found.get(q, found["other"]).append(entry)
    return found


def draft_model(
    g: Graph,
    tags: dict[str, TagInfo],
    data_tags: set[str],
    history_path: str,
    tags_path: str,
    kg_path: str,
) -> dict:
    streams = extract_streams(g)
    model = {
        "plant": g.plant,
        "data": {"history": history_path, "tags": tags_path, "kg": kg_path, "grid": "1min"},
        "components": [],
        "streams": [],
        "inventories": [],
        "envelopes": [],
        "windows": {"balance": "1h", "detect": "24h"},
        "baseline": {
            "start": "TODO: start of a period of known normal operation",
            "end": "TODO: end of that period",
        },
        "notes": [],
    }
    components = []
    for s in streams:
        m = _measurements(s, g, tags, data_tags)
        meter_text = " ".join(
            e["kg_name"] + " " + e["description"] for e in m["mass_flow"] + m["volume_flow"]
        )
        meter = _meter_type(meter_text)
        entry = {
            "id": s.id,
            "name": s.describe(),
            "from": s.src,
            "to": s.dst,
            "service": s.service,
            "utility": s.utility,
            "include": not s.utility,
            "kg_items": s.items,
            "machines": s.machines,
        }
        if m["mass_flow"]:
            e = m["mass_flow"][0]
            entry["flow"] = {
                "tag": e["tag"],
                "units": e["units"],
                "basis": "mass",
                "meter": meter or "TODO: meter type",
                "accuracy_pct": METER_DEFAULTS.get(meter, "TODO: accuracy % of reading"),
            }
        elif m["volume_flow"]:
            e = m["volume_flow"][0]
            entry["flow"] = {
                "tag": e["tag"],
                "units": e["units"],
                "basis": "volume",
                "meter": meter or "TODO: meter type",
                "accuracy_pct": METER_DEFAULTS.get(meter, "TODO: accuracy % of reading"),
            }
        elif s.utility:
            entry["flow"] = None
        else:
            entry["flow"] = None
            entry["estimate"] = (
                'TODO: unmeasured stream. Give {"value_kgh": x, "sigma_kgh": y} '
                'from the process description, or "free" to let the balance '
                "calculate it"
            )
        if m["temperature"]:
            e = m["temperature"][0]
            entry["temperature"] = {"tag": e["tag"], "units": e["units"]}
        if entry.get("flow") and entry["flow"]["basis"] == "volume":
            if m["density"]:
                e = m["density"][0]
                entry["density"] = {
                    "tag": e["tag"],
                    "units": e["units"],
                    "accuracy_abs": DENSITY_DEFAULTS["densitometer"],
                }
            else:
                entry["density"] = (
                    "TODO: density for the volume-to-mass conversion: a relation "
                    '{"correlation": ..., "params": ..., "w": ..., "T": ...} '
                    'or a fixed {"value": ...}'
                )
        elif m["density"]:
            e = m["density"][0]
            entry["density_reading"] = {"tag": e["tag"], "units": e["units"]}
        if m["fraction"]:
            entry["composition"] = {}
            for e in m["fraction"]:
                comp = _component_name(e["description"] + " " + e["kg_name"])
                if comp not in components:
                    components.append(comp)
                entry["composition"][comp] = {
                    "tag": e["tag"],
                    "units": e["units"],
                    "accuracy_abs": "TODO: analyzer accuracy in tag units",
                }
        if (
            m["density"]
            and m["fraction"]
            and entry.get("flow")
            and entry["flow"]["basis"] == "volume"
        ):
            entry["density_check"] = (
                "TODO: density relation to check the measured density against "
                "the analyzer and temperature, or null"
            )
        valves = []
        for v in s.control_valves:
            pos = [
                t for t in (f"{v}.POS", f"{v}.POSITION", f"{v}.ZT", f"{v}.OUT") if t in data_tags
            ]
            ctrl = [e["source"] for e in g.in_edges(v, "ACTUATES")]
            op = [f"{c}.OP" for c in ctrl if f"{c}.OP" in data_tags]
            valves.append({"tag": v, "position_tag": (pos or op or [None])[0]})
        entry["valves"] = valves
        if not entry["include"]:
            entry["exclude_reason"] = "utility (confirm)"
        model["streams"].append(entry)
    model["components"] = components

    for eq, insts in level_instruments(g).items():
        cands = []
        for i in insts:
            cands += map_tag(g.nodes.get(i, {}).get("tag") or i, [], data_tags)
        lt = next(
            (
                c
                for c in cands
                if quantity_of(tags[c].units if c in tags else "") in ("length", "percent")
            ),
            None,
        )
        model["inventories"].append(
            {
                "equipment": eq,
                "level": {
                    "tag": lt or "TODO: level tag",
                    "units": tags[lt].units if lt in tags else "",
                    "accuracy_abs": "TODO: level accuracy in tag units",
                },
                "geometry": (
                    'TODO: {"type": "vertical_cylinder", "diameter_m": d, '
                    '"fixed_volume_m3": v0} or {"type": "table", "level": [...], '
                    '"volume_m3": [...]}'
                ),
                "density": "TODO: density of the vessel contents (tag, relation or value)",
                "composition": "TODO: composition of the contents, usually the outlet stream's"
                if components
                else None,
            }
        )

    process_eq = sorted(
        {
            x
            for s in model["streams"]
            if s["include"]
            for x in (s["from"], s["to"])
            if g.nodes.get(x, {}).get("type") == "Equipment"
        }
    )
    # streams with both ends inside the envelope never enter its balance
    for s in model["streams"]:
        if s["include"] and not s.get("flow") and s["from"] in process_eq and s["to"] in process_eq:
            s["estimate"] = "internal"

    # utility streams leaving process equipment: if process material is lost into a
    # utility (a tube leak), their analyzers are where it shows
    watch = []
    for s, st in zip(model["streams"], streams, strict=False):
        if s["include"] or s["from"] not in process_eq:
            continue
        for inst in st.instruments:
            node = g.nodes.get(inst, {})
            for t in map_tag(node.get("tag") or inst, st.readouts.get(inst, []), data_tags):
                if t not in watch:
                    watch.append(t)
    model["envelopes"].append(
        {
            "id": "overall",
            "equipment": process_eq,
            "watch_tags": watch,
            "note": "every process item on the drawing; confirm",
        }
    )
    return model


def _todos(obj, path="") -> list[str]:
    out = []
    if isinstance(obj, str) and obj.startswith(TODO):
        out.append(f"{path}: {obj}")
    elif isinstance(obj, dict):
        for k, v in obj.items():
            out += _todos(v, f"{path}.{k}" if path else k)
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            out += _todos(v, f"{path}[{i}]")
    return out


def check_model(model: dict, data_tags: set[str]) -> list[str]:
    """Problems that stop a run: open TODOs, tags missing from the data, bad references."""
    problems = _todos({k: v for k, v in model.items() if k != "notes"})
    stream_ids = {s["id"] for s in model["streams"]}
    eq_all = {x for s in model["streams"] for x in (s["from"], s["to"])}

    def need(tag, where):
        if tag and tag not in data_tags:
            problems.append(f"{where}: tag {tag!r} is not in the data")

    for s in model["streams"]:
        if not s.get("include", True):
            continue
        if s.get("flow"):
            need(s["flow"].get("tag"), f"stream {s['id']} flow")
        elif not s.get("estimate"):
            problems.append(f"stream {s['id']}: no flow meter and no estimate")
        for key in ("density", "temperature", "density_check"):
            spec = s.get(key)
            if isinstance(spec, dict):
                need(spec.get("tag"), f"stream {s['id']} {key}")
                for sub in ("w", "T"):
                    if isinstance(spec.get(sub), dict):
                        need(spec[sub].get("tag"), f"stream {s['id']} {key}.{sub}")
        for comp, spec in (s.get("composition") or {}).items():
            if isinstance(spec, dict):
                need(spec.get("tag"), f"stream {s['id']} composition {comp}")
    for inv in model["inventories"]:
        if inv.get("include", True) and isinstance(inv.get("level"), dict):
            need(inv["level"].get("tag"), f"inventory {inv['equipment']}")
    for env in model["envelopes"]:
        for eq in env["equipment"]:
            if eq not in eq_all:
                problems.append(f"envelope {env['id']}: {eq} is on no stream")
    for chk in model.get("checks", []):
        if chk.get("stream") not in stream_ids:
            problems.append(f"check refers to unknown stream {chk.get('stream')}")
    return problems


def _drop_none(value: Any) -> Any:
    if isinstance(value, dict):
        return {k: _drop_none(v) for k, v in value.items() if v is not None}
    if isinstance(value, list):
        return [_drop_none(v) for v in value if v is not None]
    return value


def load_model(path: str | Path) -> dict:
    return tomllib.loads(Path(path).read_text(encoding="utf-8"))


def save_model(model: dict, path: str | Path) -> None:
    Path(path).write_text(_toml_dumps(_drop_none(model)), encoding="utf-8", newline="\n")
