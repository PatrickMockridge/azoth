"""Read native P&ID sheets (`.pnid.toml` or a set manifest) as page extractions.

This is the deterministic bridge between azoth's native drawing document and
the knowledge graph: no PDF, no vision, no DEXPI writer. It reads the same
TOML the drawing window edits, keeping each native item, pipe, balloon and
signal, pairing off-page connectors across sheets and routing cross-sheet
signals through their connector pairs.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path
from typing import Any

from .models import (
    Boundary,
    Component,
    Equipment,
    Instrument,
    Line,
    OffPageConnector,
    PageExtraction,
    ProcessRef,
    SheetInfo,
    Signal,
)

EQUIPMENT_KINDS = {
    "Agitator": "agitator",
    "AirCoolingSystem": "air_cooler",
    "AirEjector": "ejector",
    "Boiler": "boiler",
    "CentrifugalBlower": "blower",
    "CentrifugalCompressor": "compressor",
    "CentrifugalPump": "centrifugal_pump",
    "Chimney": "stack",
    "ConvectionDryer": "dryer",
    "Conveyor": "conveyor",
    "DryCoolingTower": "cooling_tower",
    "ElectricHeater": "heater",
    "EjectorPump": "ejector",
    "FilteringCentrifuge": "centrifuge",
    "Flare": "flare",
    "Furnace": "furnace",
    "GasTurbine": "gas_turbine",
    "GravitationalSeparator": "separator",
    "HeatExchanger": "heat_exchanger",
    "LiquidFilter": "filter",
    "PlateHeatExchanger": "heat_exchanger",
    "PressureVessel": "vessel",
    "ProcessColumn": "column",
    "ReciprocatingCompressor": "compressor",
    "ReciprocatingPump": "positive_displacement_pump",
    "RotaryCompressor": "compressor",
    "RotaryPump": "positive_displacement_pump",
    "ScrubbingSeparator": "scrubber",
    "SteamGenerator": "boiler",
    "SteamTurbine": "turbine",
    "StorageTank": "tank",
    "Tank": "tank",
    "TubularHeatExchanger": "heat_exchanger",
    "WetCoolingTower": "cooling_tower",
}

COMPONENT_KINDS = {
    "AngleGlobeValve": "angle_valve",
    "BallValve": "ball_valve",
    "BlindFlange": "blind",
    "ButterflyValve": "butterfly_valve",
    "CheckValve": "check_valve",
    "Compensator": "expansion_joint",
    "FlameArrestor": "flame_arrestor",
    "Flange": "other",
    "FlowMeasuringElement": "flow_element",
    "Funnel": "other",
    "GateValve": "gate_valve",
    "GlobeCheckValve": "check_valve",
    "GlobeValve": "globe_valve",
    "Hose": "flexible_hose",
    "LineBlind": "spectacle_blind",
    "NeedleValve": "needle_valve",
    "PipeCoupling": "other",
    "PipeReducer": "reducer",
    "PipeTee": "tee",
    "PlugValve": "plug_valve",
    "PropertyBreak": "other",
    "RestrictionOrifice": "other",
    "RuptureDisc": "rupture_disc",
    "SightGlass": "sight_glass",
    "Silencer": "other",
    "SpringLoadedGlobeSafetyValve": "relief_valve",
    "StaticMixer": "other",
    "SteamTrap": "steam_trap",
    "Strainer": "strainer",
    "SwingCheckValve": "check_valve",
    "TurbineFlowMeter": "flow_element",
    "VolumeFlowMeasuringElement": "flow_element",
    "MassFlowMeasuringElement": "flow_element",
    "VenturiTube": "flow_element",
    "ElectromagneticFlowMeter": "flow_element",
    "FlowNozzle": "flow_element",
    "VariableAreaFlowMeter": "flow_element",
}

SIGNAL_CONNECTOR_CLASSES = {
    "FlowInSignalOffPageConnector",
    "FlowOutSignalOffPageConnector",
}


def _load_document(path: Path) -> dict[str, Any]:
    return tomllib.loads(path.read_text(encoding="utf-8"))


def _document_files(source: Path) -> list[tuple[str, str, Path]]:
    """[(drawing number, title, file)] for a set manifest or one native document."""
    text = source.read_text(encoding="utf-8")
    document = tomllib.loads(text)
    if "sheet" in document and "schema_version" in document and "items" not in document:
        base = source.parent
        return [
            (entry["number"], entry.get("title", ""), base / entry["file"])
            for entry in document.get("sheet", [])
            if entry.get("kind", "process") != "legend"
        ]
    number = document.get("id") or document.get("title_block", {}).get("drawing_no") or source.stem
    title = document.get("title_block", {}).get("title", "")
    return [(number, title, source)]


def _port_ref(item_id: str) -> str:
    return item_id


def _page_extraction(
    page_no: int,
    number: str,
    title: str,
    document: dict[str, Any],
) -> tuple[PageExtraction, dict[str, dict[str, Any]], dict[str, dict[str, Any]]]:
    items = {item["id"]: item for item in document.get("items", [])}
    bubbles = {bubble["id"]: bubble for bubble in document.get("bubbles", [])}
    actuated = {
        actuation["valve"]: actuation["actuator"] for actuation in document.get("actuations", [])
    }
    title_block = document.get("title_block", {})
    sheet = SheetInfo(
        drawing_number=number,
        title=title_block.get("title") or title,
        revision=title_block.get("revision"),
        drawing_type="pid",
    )
    equipment: list[Equipment] = []
    components: list[Component] = []
    instruments: list[Instrument] = []
    off_pages: list[OffPageConnector] = []
    boundaries: list[Boundary] = []
    signal_connectors: dict[str, dict[str, Any]] = {}
    for item in document.get("items", []):
        item_id = item["id"]
        cls = item.get("dexpi_class", "")
        kind = item.get("kind", "")
        tag = item.get("tag")
        attrs = dict(item.get("attrs") or {})
        if cls in SIGNAL_CONNECTOR_CLASSES:
            signal_connectors[item_id] = item
            continue
        if kind == "actuator":
            continue
        if kind == "equipment":
            equipment.append(
                Equipment(
                    id=item_id,
                    tag=tag,
                    name=attrs.get("Service"),
                    kind=EQUIPMENT_KINDS.get(cls, "other"),
                    attributes={k: v for k, v in attrs.items() if k != "Service"},
                )
            )
        elif kind == "off_page":
            off = item.get("off_page") or {}
            if off.get("ref_drawing") or off.get("ref_connector"):
                line_number = attrs.get("LineNumber")
                if not line_number:
                    for pipe in document.get("pipes", []):
                        if pipe.get("from_item") == item_id or pipe.get("to_item") == item_id:
                            line_number = pipe.get("line_number")
                            if line_number:
                                break
                off_pages.append(
                    OffPageConnector(
                        id=item_id,
                        tag=tag,
                        name=attrs.get("Remote"),
                        direction="in" if cls.startswith("FlowIn") else "out",
                        other_drawing=off.get("ref_drawing"),
                        other_item=attrs.get("Remote"),
                        line_number=line_number,
                        attributes={"partner_zone": attrs.get("PartnerZone")},
                    )
                )
            else:
                label = attrs.get("Service") or tag or item_id
                boundaries.append(
                    Boundary(
                        id=item_id,
                        tag=tag,
                        name=label,
                        direction="source" if cls.startswith("FlowIn") else "sink",
                    )
                )
        elif kind == "piping_component":
            component_kind = COMPONENT_KINDS.get(cls, "other")
            fail = attrs.get("FailPosition")
            if item_id in actuated or (tag or "").split("-", 1)[0] in {"FV", "LV", "PV", "TV"}:
                component_kind = "control_valve"
            components.append(
                Component(
                    id=item_id,
                    tag=tag,
                    name=attrs.get("Service"),
                    kind=component_kind,
                    actuator="pneumatic" if item_id in actuated else None,
                    fail_position=fail if fail in {"FO", "FC", "FL", "FI"} else None,
                    size=attrs.get("Size"),
                    attributes={
                        **{
                            k: v
                            for k, v in attrs.items()
                            if k not in ("FailPosition", "Service", "Size")
                        },
                        **({"fail_position": fail} if fail else {}),
                    },
                )
            )
        elif kind == "annotation":
            continue
    for bubble in document.get("bubbles", []):
        if bubble.get("kind") == "interlock":
            continue
        tag = bubble.get("tag") or bubble.get("id")
        location = "field" if bubble.get("location") == "Field" else "dcs"
        attached_to = bubble.get("attached_to")
        process_ref = None
        if attached_to:
            if attached_to in items:
                process_ref = ProcessRef(item=attached_to)
            else:
                process_ref = ProcessRef(line=attached_to)
        instruments.append(
            Instrument(
                id=bubble.get("id") or tag,
                tag=tag,
                location=location,
                measures=process_ref,
                attributes={k: v for k, v in (bubble.get("attrs") or {}).items() if k != "Note"}
                | ({"kind": "interlock"} if bubble.get("kind") == "interlock" else {}),
                name=(bubble.get("attrs") or {}).get("Note"),
            )
        )
    lines: list[Line] = []
    for pipe in document.get("pipes", []):
        from_item = pipe.get("from_item")
        to_item = pipe.get("to_item")
        if from_item not in items and from_item not in bubbles:
            continue
        if to_item not in items and to_item not in bubbles:
            continue
        lines.append(
            Line(
                id=pipe["id"],
                line_number=pipe.get("line_number"),
                size=pipe.get("dn"),
                service=pipe.get("fluid_code"),
                from_=from_item,
                to=to_item,
                path=[],
                flow_direction="shown",
            )
        )
    extraction = PageExtraction(
        page=page_no,
        sheet=sheet,
        equipment=equipment,
        components=components,
        instruments=instruments,
        lines=lines,
        off_page_connectors=off_pages,
        boundaries=boundaries,
    )
    return extraction, signal_connectors, items


def _local_signal_map(
    document: dict[str, Any], signal_connectors: dict[str, dict[str, Any]]
) -> dict[str, str]:
    """Map each signal connector to its local non-connector signal endpoint."""
    local: dict[str, str] = {}
    for signal in document.get("signals", []):
        source, target = signal.get("source"), signal.get("target")
        if source in signal_connectors and target and target not in signal_connectors:
            local.setdefault(source, target)
        if target in signal_connectors and source and source not in signal_connectors:
            local.setdefault(target, source)
    return local


def _ref_for(endpoint: str, document: dict[str, Any]) -> str:
    """A tag or local id that resolves in the graph across sheets."""
    for trip in document.get("trips", []):
        if trip.get("id") == endpoint:
            match = re.match(r"(?:Stop|Start|Open|Close)\s+(.+)", str(trip.get("text", "")))
            return match.group(1).strip() if match else endpoint
    for bubble in document.get("bubbles", []):
        if bubble.get("id") == endpoint or bubble.get("tag") == endpoint:
            return str(bubble.get("tag") or bubble.get("id"))
    for item in document.get("items", []):
        if item.get("id") == endpoint:
            return str(item.get("tag") or item.get("id"))
    return endpoint


def native_pages(source: str | Path) -> list[PageExtraction]:
    """Read a native P&ID or set manifest as page extractions."""
    source = Path(source)
    files = _document_files(source)
    pages: list[PageExtraction] = []
    loaded: list[tuple[Path, dict[str, Any], dict[str, dict[str, Any]], dict[str, str]]] = []
    connectors: dict[tuple[int, str], dict[str, Any]] = {}
    local_other: dict[tuple[int, str], str] = {}
    for page_no, (number, title, path) in enumerate(files, 1):
        document = _load_document(path)
        extraction, signal_connectors, _items = _page_extraction(page_no, number, title, document)
        pages.append(extraction)
        local = _local_signal_map(document, signal_connectors)
        for connector_id, connector in signal_connectors.items():
            connectors[(page_no, connector_id)] = connector
            if connector_id in local:
                local_other[(page_no, connector_id)] = local[connector_id]
        loaded.append(
            (
                path,
                document,
                signal_connectors,
                {k: _ref_for(v, document) for k, v in local.items()},
            )
        )
    # Pair signal connectors across sheets and route the local endpoints.
    sheet_of_page = {page_no: page.sheet.drawing_number for page_no, page in enumerate(pages, 1)}

    def partner_of(page_no: int, connector_id: str) -> tuple[int, str] | None:
        connector = connectors[(page_no, connector_id)]
        off = connector.get("off_page") or {}
        ref_drawing = off.get("ref_drawing")
        ref_number = off.get("ref_connector")
        own_number = off.get("number")
        if not ref_drawing or not ref_number:
            return None
        for (other_page, other_id), other in connectors.items():
            if other_page == page_no:
                continue
            if sheet_of_page.get(other_page) != ref_drawing:
                continue
            other_off = other.get("off_page") or {}
            if str(other_off.get("number")) != str(ref_number):
                continue
            if str(other_off.get("ref_drawing")) != str(sheet_of_page.get(page_no)):
                continue
            if str(other_off.get("ref_connector")) != str(own_number):
                continue
            return other_page, other_id
        return None

    emitted: set[tuple[int, str, str]] = set()

    def emit(page_no: int, source_ref: str, target_ref: str) -> None:
        key = (page_no, source_ref, target_ref)
        if key in emitted or source_ref == target_ref:
            return
        emitted.add(key)
        pages[page_no - 1].signals.append(
            Signal(from_=source_ref, to=target_ref, type="unknown", purpose="unknown")
        )

    for page_no, (_path, document, signal_connectors, local_refs) in enumerate(loaded, 1):
        interlocks = {
            bubble["id"]
            for bubble in document.get("bubbles", [])
            if bubble.get("kind") == "interlock"
        }
        interlock_in: dict[str, list[str]] = {key: [] for key in interlocks}
        interlock_out: dict[str, list[str]] = {key: [] for key in interlocks}
        for signal in document.get("signals", []):
            source, target = signal.get("source"), signal.get("target")
            if target in interlocks and source:
                interlock_in[target].append(source)
            elif source in interlocks and target:
                interlock_out[source].append(target)

        def endpoint_ref(
            ref: str,
            page_no: int = page_no,
            document: dict[str, Any] = document,
            signal_connectors: dict[str, dict[str, Any]] = signal_connectors,
        ) -> str:
            if ref in signal_connectors:
                partner = partner_of(page_no, ref)
                if partner is not None:
                    partner_refs = loaded[partner[0] - 1][3]
                    if partner[1] in partner_refs:
                        return partner_refs[partner[1]]
            return _ref_for(ref, document)

        for interlock in interlocks:
            for source in interlock_in[interlock]:
                for target in interlock_out[interlock]:
                    key = (page_no, endpoint_ref(source), endpoint_ref(target))
                    if key in emitted or key[1] == key[2]:
                        continue
                    emitted.add(key)
                    pages[page_no - 1].signals.append(
                        Signal(
                            from_=key[1],
                            to=key[2],
                            type="electrical",
                            purpose="trip",
                        )
                    )
        for signal in document.get("signals", []):
            source, target = signal.get("source"), signal.get("target")
            if source in interlocks or target in interlocks:
                continue
            if source in signal_connectors and target in signal_connectors:
                continue
            if source in signal_connectors:
                partner = partner_of(page_no, source)
                if partner is not None:
                    partner_refs = loaded[partner[0] - 1][3]
                    source_ref = partner_refs.get(partner[1])
                    target_ref = local_refs.get(source) or _ref_for(target or "", document)
                    if source_ref and target_ref:
                        emit(partner[0], source_ref, target_ref)
            elif target in signal_connectors:
                partner = partner_of(page_no, target)
                if partner is not None:
                    partner_refs = loaded[partner[0] - 1][3]
                    source_ref = local_refs.get(target) or _ref_for(source or "", document)
                    target_ref = partner_refs.get(partner[1])
                    if source_ref and target_ref:
                        emit(page_no, source_ref, target_ref)
            elif source and target:
                emit(page_no, _ref_for(source, document), _ref_for(target, document))
    return pages
