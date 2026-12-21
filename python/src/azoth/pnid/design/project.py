"""Project a P&ID design model onto the native editable drawing document.

The design model says what the process needs; the native ``PnidDocument`` says
where it is drawn. This is a one-way projection used to generate a new sheet,
not a synchronisation protocol with an existing drawing. The native renderer
and DEXPI writer remain the only drawing and exchange paths.
"""

from __future__ import annotations

import itertools
import math
import tomllib
from dataclasses import dataclass, field
from typing import Any

from azoth._toml import dumps as toml_dumps

from . import data
from .isa import parse_isa_tag
from .model import (
    Equipment,
    Interlock,
    Item,
    Line,
    PidModel,
)
from .profile import Profile, format_size
from .symbol_map import UnmappedItem, symbol_for

SCALE = 0.254  # design sheet units (100 per inch) to native millimetres
MARGIN = 18.0

EQUIPMENT_SYMBOLS: dict[str, str] = {
    "vessel": "PressureVessel",
    "drum": "PressureVessel",
    "column": "ProcessColumn",
    "reactor": "PressureVessel",
    "tank": "StorageTank",
    "sphere": "StorageTank",
    "exchanger": "TubularHeatExchanger",
    "reboiler": "TubularHeatExchanger",
    "condenser": "TubularHeatExchanger",
    "air-cooler": "AirCoolingSystem",
    "heater": "TubularHeatExchanger",
    "pump-centrifugal": "CentrifugalPump",
    "pump-pd": "ReciprocatingPump",
    "compressor": "CentrifugalCompressor",
    "blower": "CentrifugalBlower",
    "vacuum-pump": "RotaryCompressor",
    "turbine": "SteamTurbine",
    "motor": "AlternatingCurrentMotor",
    "filter": "LiquidFilter",
    "heater-fired": "Furnace",
    "boiler": "SteamGenerator",
    "cooling-tower": "WetCoolingTower",
    "scrubber": "ScrubbingSeparator",
    "silo": "Silo",
    "bin": "Silo",
    "conveyor": "Conveyor",
    "dryer": "ConvectionDryer",
    "stack": "Chimney",
    "agitator": "Agitator",
    "other": "PressureVessel",
    "package": "TransportableContainer",
}

EQUIPMENT_BY_UPSTREAM_SYMBOL: dict[str, str] = {
    "equipment/air-cooler": "AirCoolingSystem",
    "equipment/bag-filter": "LiquidFilter",
    "equipment/bin": "Silo",
    "equipment/blower-fan": "CentrifugalBlower",
    "equipment/boiler-watertube": "SteamGenerator",
    "equipment/centrifuge": "FilteringCentrifuge",
    "equipment/clarifier": "SedimentalCentrifuge",
    "equipment/column-packed": "ProcessColumn",
    "equipment/column-trayed": "ProcessColumn",
    "equipment/compressor-centrifugal": "CentrifugalCompressor",
    "equipment/compressor-reciprocating": "ReciprocatingCompressor",
    "equipment/compressor-screw": "RotaryCompressor",
    "equipment/conveyor-belt": "Conveyor",
    "equipment/cooling-tower": "WetCoolingTower",
    "equipment/cyclone": "GravitationalSeparator",
    "equipment/deaerator": "PressureVessel",
    "equipment/driver-motor": "AlternatingCurrentMotor",
    "equipment/driver-steam-turbine": "SteamTurbine",
    "equipment/drum-knockout-boot": "ScrubbingSeparator",
    "equipment/dryer-rotary": "ConvectionDryer",
    "equipment/economizer": "TubularHeatExchanger",
    "equipment/ejector": "EjectorPump",
    "equipment/exchanger-double-pipe": "TubularHeatExchanger",
    "equipment/exchanger-hairpin": "TubularHeatExchanger",
    "equipment/exchanger-plate": "PlateHeatExchanger",
    "equipment/exchanger-shell-tube": "TubularHeatExchanger",
    "equipment/filter": "LiquidFilter",
    "equipment/fired-heater": "Furnace",
    "equipment/flare-elevated": "Flare",
    "equipment/pump-centrifugal": "CentrifugalPump",
    "equipment/pump-diaphragm": "ReciprocatingPump",
    "equipment/pump-gear": "RotaryPump",
    "equipment/pump-metering": "ReciprocatingPump",
    "equipment/pump-positive-displacement": "ReciprocatingPump",
    "equipment/pump-screw": "RotaryPump",
    "equipment/pump-submersible": "CentrifugalPump",
    "equipment/pump-vertical-inline": "CentrifugalPump",
    "equipment/reactor-jacketed": "PressureVessel",
    "equipment/reboiler-kettle": "TubularHeatExchanger",
    "equipment/scrubber": "ScrubbingSeparator",
    "equipment/silo": "Silo",
    "equipment/sphere": "StorageTank",
    "equipment/stack": "Chimney",
    "equipment/tank-agitated": "StorageTank",
    "equipment/tank-atmospheric": "StorageTank",
    "equipment/tank-dome-roof": "StorageTank",
    "equipment/tank-floating-roof": "StorageTank",
    "equipment/vacuum-pump": "RotaryCompressor",
    "equipment/vessel-horizontal": "PressureVessel",
    "equipment/vessel-vertical": "PressureVessel",
}

UPSTREAM_TO_NATIVE: dict[str, str] = {
    "fittings/blind-flange": "LineBlind",
    "fittings/cap": "BlindFlange",
    "fittings/desuperheater": "StaticMixer",
    "fittings/drain-funnel": "Funnel",
    "fittings/expansion-joint": "Compensator",
    "fittings/flame-arrester": "FlameArrestor",
    "fittings/hose-connection": "Hose",
    "fittings/plug": "BlindFlange",
    "fittings/reducer-concentric": "PipeReducer",
    "fittings/reducer-eccentric": "PipeReducer",
    "fittings/reducer-eccentric-fob": "PipeReducer",
    "fittings/restriction-orifice": "RestrictionOrifice",
    "fittings/rotary-valve": "StraightwayValve",
    "fittings/sample-point": "Flange",
    "fittings/sight-glass": "SightGlass",
    "fittings/silencer": "Silencer",
    "fittings/spec-break": "PropertyBreak",
    "fittings/spectacle-blind": "LineBlind",
    "fittings/static-mixer": "StaticMixer",
    "fittings/steam-trap": "SteamTrap",
    "fittings/strainer": "Strainer",
    "fittings/strainer-basket": "Strainer",
    "fittings/strainer-temporary": "Strainer",
    "instruments/flowmeter-coriolis": "MassFlowMeasuringElement",
    "instruments/flowmeter-magnetic": "ElectromagneticFlowMeter",
    "instruments/flowmeter-thermal": "MassFlowMeasuringElement",
    "instruments/flowmeter-turbine": "TurbineFlowMeter",
    "instruments/flowmeter-ultrasonic": "VolumeFlowMeasuringElement",
    "instruments/flowmeter-venturi": "VenturiTube",
    "instruments/flowmeter-vortex": "VolumeFlowMeasuringElement",
    "instruments/orifice-plate": "FlowMeasuringElement",
    "instruments/thermowell": "Sensorwell",
    "valves/accessories/positioner": "ControlledActuator",
    "valves/actuators/diaphragm": "ControlledActuator",
    "valves/actuators/handwheel": "ControlledActuator",
    "valves/actuators/lever": "ControlledActuator",
    "valves/actuators/motor": "ControlledActuator",
    "valves/actuators/piston": "ControlledActuator",
    "valves/actuators/solenoid": "ControlledActuator",
    "valves/bodies/angle": "AngleGlobeValve",
    "valves/bodies/ball": "BallValve",
    "valves/bodies/butterfly": "ButterflyValve",
    "valves/bodies/diaphragm": "StraightwayValve",
    "valves/bodies/gate": "GateValve",
    "valves/bodies/globe": "GlobeValve",
    "valves/bodies/knife-gate": "GateValve",
    "valves/bodies/needle": "NeedleValve",
    "valves/bodies/pinch": "StraightwayValve",
    "valves/bodies/plug": "PlugValve",
    "valves/bodies/three-way": "GlobeValve",
    "valves/check": "SwingCheckValve",
    "valves/check-lift": "GlobeCheckValve",
    "valves/dbb-integral": "GateValve",
    "valves/regulator-self-contained": "StraightwayValve",
    "valves/relief-psv": "SpringLoadedGlobeSafetyValve",
    "valves/rupture-disc": "RuptureDisc",
    "valves/stop-check": "GlobeCheckValve",
}


def _native_symbols() -> dict[str, dict]:
    document = tomllib.loads(data.path("native_symbols.toml").read_text(encoding="utf-8"))
    return {row["key"]: row for row in document["symbol"]}


def _native_for_upstream(symbol_id: str) -> str:
    key = UPSTREAM_TO_NATIVE.get(symbol_id)
    if key is None:
        raise ValueError(f"no native symbol for upstream symbol {symbol_id!r}")
    return key


def _equipment_key(equipment: Equipment) -> str:
    if equipment.symbol:
        key = EQUIPMENT_BY_UPSTREAM_SYMBOL.get(equipment.symbol)
        if key:
            return key
    if equipment.kind == "pump-pd" and equipment.symbol:
        return EQUIPMENT_BY_UPSTREAM_SYMBOL.get(equipment.symbol, "ReciprocatingPump")
    key = EQUIPMENT_SYMBOLS.get(equipment.kind)
    if key is None:
        raise ValueError(f"no native equipment symbol for kind {equipment.kind!r}")
    return key


def _side_for_nozzle(nozzle) -> str:
    explicit = {"up": "north", "down": "south", "left": "west", "right": "east"}.get(
        nozzle.side or ""
    )
    if explicit:
        return explicit
    service = (nozzle.service or "").lower()
    if any(word in service for word in ("vent", "relief", "top")):
        return "north"
    if any(word in service for word in ("drain", "bottom", "bottoms")):
        return "south"
    if any(word in service for word in ("outlet", "discharge", "out")):
        return "east"
    return "west"


def _rotate_point(x: float, y: float, degrees: float) -> tuple[float, float]:
    radians = math.radians(degrees)
    return (
        x * math.cos(radians) - y * math.sin(radians),
        x * math.sin(radians) + y * math.cos(radians),
    )


def _rotation_for(dx: float, dy: float) -> float:
    if abs(dx) >= abs(dy):
        return 0.0 if dx >= 0 else 180.0
    return 90.0 if dy >= 0 else 270.0


@dataclass
class _Node:
    item_id: str
    item: dict
    in_port: str | None = None
    out_port: str | None = None
    x: float | None = None
    y: float | None = None
    synthetic: bool = False
    design_tee: bool = False
    side_item: Item | None = None
    boundary: bool = False
    tap_tags: list[str] = field(default_factory=list)


class _Projector:
    def __init__(self, model: PidModel, profile: Profile, sheet: str | None):
        self.model = model
        self.profile = profile
        self.sheet = sheet
        self.native = _native_symbols()
        self.items: list[dict] = []
        self.pipes: list[dict] = []
        self.bubbles: list[dict] = []
        self.signals: list[dict] = []
        self.actuations: list[dict] = []
        self.notes: list[dict] = []
        self.trips: list[dict] = []
        self.lines_meta: dict[str, dict] = {}
        self.counters: dict[str, int] = {}
        self.equipment: dict[str, dict] = {}
        self.tag_item: dict[str, str] = {}
        self.tee_items: dict[str, _Node] = {}
        self.tee_free: dict[str, list[str]] = {}
        self.line_node: dict[str, list[_Node]] = {}
        self.line_pipes: dict[str, list[str]] = {}
        self.line_tap_fraction: dict[tuple[str, str], float] = {}
        self.tap_targets: dict[str, tuple[str, ...]] = {}
        self.bubble_xy: dict[str, tuple[float, float]] = {}
        self.bubble_target: dict[str, tuple[str | None, str | None, list[float] | None]] = {}
        self.sheet_info = self._selected_sheet()
        width_in = profile.data.get("sheet", {}).get("width_in", 34)
        height_in = profile.data.get("sheet", {}).get("height_in", 22)
        self.width = float(width_in) * 25.4
        self.height = float(height_in) * 25.4

    def _selected_sheet(self) -> dict:
        sheets = self.model.sheets
        if not sheets:
            return {"number": "PID-101", "title": self.model.title, "revisions": []}
        if len(sheets) > 1:
            numbers = ", ".join(sheet.number for sheet in sheets)
            raise ValueError(
                f"design has {len(sheets)} sheets ({numbers}); "
                "multi-sheet projection is not yet available"
            )
        if self.sheet is not None and self.sheet != sheets[0].number:
            raise ValueError(f"sheet {self.sheet!r} is not in the design")
        return sheets[0].model_dump()

    def id(self, prefix: str) -> str:
        self.counters[prefix] = self.counters.get(prefix, 0) + 1
        return f"{prefix}-{self.counters[prefix]}"

    def item(
        self,
        key: str,
        x: float,
        y: float,
        tag: str | None = None,
        rotation: float = 0.0,
        attrs: dict[str, str] | None = None,
        ports: list[dict] | None = None,
    ) -> dict:
        symbol = self.native.get(key)
        if symbol is None:
            raise ValueError(f"native symbol {key!r} is not in the catalogue")
        item_id = self.id(key)
        if ports is None:
            ports = [
                {
                    "name": port["name"],
                    "side": port["side"],
                    "dx": port["dx"],
                    "dy": port["dy"],
                    "nozzle_id": f"{item_id}-{port['name']}",
                    "attrs": {},
                    "node_attrs": {},
                }
                for port in symbol.get("ports", [])
            ]
        item = {
            "id": item_id,
            "dexpi_class": key,
            "kind": symbol["kind"],
            "x": round(float(x), 3),
            "y": round(float(y), 3),
            "tag": tag,
            "ports": ports,
            "attrs": attrs or {},
            "rotation": float(rotation),
            "mirrored": False,
            "chambers": {},
        }
        self.items.append(item)
        if tag:
            self.tag_item[tag] = item_id
        return item

    def add_pipe(
        self, from_item: str, from_port: str, to_item: str, to_port: str, line: Line | None = None
    ) -> str:
        pipe_id = self.id("PipingNetworkSegment")
        metadata: dict[str, Any] = {
            "id": pipe_id,
            "from_item": from_item,
            "from_port": from_port,
            "to_item": to_item,
            "to_port": to_port,
            "attrs": {},
        }
        if line is not None:
            metadata.update(
                {
                    "line_number": self.profile.line_number(line),
                    "fluid_code": line.fluid,
                    "dn": f'{format_size(line.size)}"',
                    "piping_class": line.spec,
                    "insulation": line.insulation,
                }
            )
        self.pipes.append({k: v for k, v in metadata.items() if v is not None})
        if line is not None:
            self.line_pipes.setdefault(line.seq, []).append(pipe_id)
        return pipe_id

    def _equipment_attrs(self, equipment: Equipment) -> dict[str, str]:
        attrs = {"Ident": equipment.tag}
        for key, value in (
            ("Service", equipment.name),
            ("DesignP", equipment.design_p_barg),
            ("DesignT", equipment.design_t_c),
            ("Material", equipment.material),
            ("Size", equipment.size),
            ("Type", equipment.type),
            ("Driver", equipment.driver),
        ):
            if value is not None:
                attrs[key] = str(value)
        if equipment.basis:
            attrs["AzothBasis"] = "; ".join(
                f"{basis.rule or '-'}: {basis.reason}" for basis in equipment.basis
            )
        return attrs

    def place_equipment(self, selected: set[str]) -> None:
        positions: dict[str, tuple[float, float]] = {}
        count = max(len(self.model.equipment), 1)
        cols = math.ceil(math.sqrt(count))
        for index, equipment in enumerate(self.model.equipment):
            if equipment.sheet and selected and equipment.sheet not in selected:
                continue
            if equipment.at:
                xy = (equipment.at[0] * SCALE, equipment.at[1] * SCALE)
            else:
                col = index % cols
                row = index // cols
                xy = (100.0 + col * 170.0, 100.0 + row * 130.0)
            positions[equipment.tag] = xy
        used: dict[str, dict[str, str]] = {}

        def use_nozzle(tag: str, nozzle: str, direction: str | None = None) -> None:
            used.setdefault(tag, {})[nozzle] = direction or ""

        for line in self.model.lines:
            if not self._line_selected(line, selected):
                continue
            for endpoint, direction in ((line.from_, "out"), (line.to, "in")):
                kind, tag, nozzle = self._endpoint(endpoint)
                if kind == "equipment" and nozzle:
                    use_nozzle(tag, nozzle, direction)
        for equipment in self.model.equipment:
            if equipment.tag not in positions:
                continue
            for nozzle in equipment.nozzles:
                for nozzle_item in nozzle.items:
                    if nozzle_item.kind in ("tap", "thermowell"):
                        use_nozzle(equipment.tag, nozzle.id, None)
                    elif nozzle_item.kind in ("valve", "other"):
                        use_nozzle(equipment.tag, nozzle.id, "out")

        for equipment in self.model.equipment:
            if equipment.tag not in positions:
                continue
            x, y = positions[equipment.tag]
            key = _equipment_key(equipment)
            symbol = self.native[key]
            bbox = symbol.get("bbox") or {
                "min_x": -10.0,
                "min_y": -10.0,
                "max_x": 10.0,
                "max_y": 10.0,
            }
            ports = []
            for nozzle in equipment.nozzles:
                if nozzle.id not in used.get(equipment.tag, {}):
                    continue
                side = _side_for_nozzle(nozzle)
                pos = 0.5 if nozzle.pos is None else max(0.0, min(1.0, float(nozzle.pos)))
                if side in ("west", "east"):
                    dx = bbox["min_x"] if side == "west" else bbox["max_x"]
                    dy = bbox["max_y"] - pos * (bbox["max_y"] - bbox["min_y"])
                else:
                    dy = bbox["min_y"] if side == "south" else bbox["max_y"]
                    dx = bbox["min_x"] + pos * (bbox["max_x"] - bbox["min_x"])
                port_attrs = {}
                direction = used[equipment.tag][nozzle.id]
                if direction:
                    port_attrs["FlowDirection"] = direction
                ports.append(
                    {
                        "name": nozzle.id,
                        "side": side,
                        "dx": round(dx, 3),
                        "dy": round(dy, 3),
                        "nozzle_id": self.id("Nozzle"),
                        "sub_tag": nozzle.id,
                        "attrs": port_attrs,
                        "node_attrs": {},
                    }
                )
            item = self.item(
                key,
                x,
                y,
                tag=equipment.tag,
                attrs=self._equipment_attrs(equipment),
                ports=ports,
            )
            self.equipment[equipment.tag] = item

    @staticmethod
    def _endpoint(endpoint: str) -> tuple[str, str, str | None]:
        for prefix in ("tee", "bl", "utility", "open"):
            if endpoint.startswith(prefix + ":"):
                return prefix, endpoint[len(prefix) + 1 :].strip(), None
        if ":" in endpoint:
            tag, nozzle = endpoint.rsplit(":", 1)
            return "equipment", tag.strip(), nozzle.strip()
        return "unknown", endpoint, None

    def _line_selected(self, line: Line, selected: set[str]) -> bool:
        if not selected:
            return True
        for endpoint in (line.from_, line.to):
            kind, tag, _ = self._endpoint(endpoint)
            if kind == "equipment":
                equipment = next((e for e in self.model.equipment if e.tag == tag), None)
                if equipment and equipment.sheet and equipment.sheet not in selected:
                    return False
        return True

    def _downstream_x(self, equipment: Equipment) -> float:
        item = self.equipment[equipment.tag]
        _side_for_nozzle(equipment.nozzles[0]) if equipment.nozzles else "east"
        return item["x"] + self.native[item["dexpi_class"]].get("bbox", {}).get("max_x", 10.0)

    def place_lines(self, selected: set[str]) -> None:
        lines = [line for line in self.model.lines if self._line_selected(line, selected)]
        # Create the items and boundary connectors up front so cross-line tees exist.
        for line in lines:
            for item in line.items:
                if isinstance(item, Item) and item.kind == "tee" and item.id:
                    self._tee_node(item.id)
        pending = list(lines)
        unresolved: list[Line] = []
        progress = True
        while pending and progress:
            progress = False
            unresolved = []
            for line in pending:
                if self._line_ready(line):
                    self._place_line(line)
                    progress = True
                else:
                    unresolved.append(line)
            pending = unresolved
        if pending:
            seqs = ", ".join(line.seq for line in pending)
            raise ValueError(f"could not resolve tee endpoints for lines {seqs}")

    def _tee_node(self, tee_id: str) -> _Node:
        if tee_id not in self.tee_items:
            item = self.item("PipeTee", 0.0, 0.0)
            node = _Node(item["id"], item, in_port="a", out_port="b", design_tee=True)
            self.tee_items[tee_id] = node
            self.tee_free[tee_id] = ["c", "d"]
        return self.tee_items[tee_id]

    def _endpoint_item(self, endpoint: str, line: Line, start: bool) -> tuple[_Node, _Node | None]:
        kind, tag, nozzle = self._endpoint(endpoint)
        if kind == "equipment":
            item = self.equipment.get(tag)
            if item is None:
                raise ValueError(f"line {line.seq}: equipment {tag} is not on the selected sheet")
            port = self._port(item, nozzle)
            node = _Node(item["id"], item, x=item["x"] + port["dx"], y=item["y"] + port["dy"])
            if start:
                node.out_port = nozzle
            else:
                node.in_port = nozzle
            return node, None
        if kind == "tee":
            node = self._tee_node(tag)
            if node.x is None or node.y is None:
                raise ValueError(f"line {line.seq}: tee {tag} has no position yet")
            port = self._free_tee_port(tag)
            item = node.item
            symbol = self.native["PipeTee"]
            port_spec = next(p for p in symbol["ports"] if p["name"] == port)
            endpoint_node = _Node(
                node.item_id,
                item,
                x=node.x + port_spec["dx"],
                y=node.y + port_spec["dy"],
            )
            if start:
                endpoint_node.out_port = port
            else:
                endpoint_node.in_port = port
            return endpoint_node, None
        if kind in ("bl", "utility", "open"):
            key = "FlowInPipeOffPageConnector" if start else "FlowOutPipeOffPageConnector"
            port_name = "out" if start else "in"
            layout = line.layout.start if start else line.layout.end
            hint = None
            if layout is not None:
                hint = layout
            xy = None
            if hint is not None:
                x, y = hint
                xy = (None if x is None else x * SCALE, None if y is None else y * SCALE)
            item = self.item(
                key, 0.0, 0.0, tag=f"{line.seq}-{'FROM' if start else 'TO'}", attrs={"Service": tag}
            )
            node = _Node(item["id"], item, boundary=True)
            if start:
                node.out_port = port_name
            else:
                node.in_port = port_name
            node.x, node.y = xy if xy else (None, None)
            return node, _BoundaryHint(node, hint)
        raise ValueError(f"line {line.seq}: unknown endpoint {endpoint!r}")

    def _free_tee_port(self, tee_id: str) -> str:
        ports = self.tee_free.get(tee_id) or []
        if not ports:
            raise ValueError(f"tee {tee_id} has no free branch port left")
        return ports.pop(0)

    @staticmethod
    def _port(item: dict, name: str) -> dict:
        for port in item["ports"]:
            if port["name"] == name:
                return port
        raise ValueError(f"item {item['id']} has no port {name!r}")

    def _line_ready(self, line: Line) -> bool:
        for endpoint in (line.from_, line.to):
            kind, tag, _ = self._endpoint(endpoint)
            if kind == "tee":
                node = self.tee_items.get(tag)
                if node is None or node.x is None or node.y is None:
                    return False
        return True

    def _place_line(self, line: Line) -> None:
        start_node, start_hint = self._endpoint_item(line.from_, line, start=True)
        end_node, end_hint = self._endpoint_item(line.to, line, start=False)

        chain: list[_Node] = [start_node]
        side_records: list[tuple[_Node, Item, int]] = []
        tap_order: list[tuple[int, str]] = []
        item_count = 0
        for item in line.items:
            item_count += 1
            if not isinstance(item, Item):
                continue
            if item.kind in ("tap", "thermowell"):
                if item.tag:
                    tap_order.append((item_count, item.tag))
                continue
            if not item.in_path and item.kind != "tee":
                tee = self.item("PipeTee", 0.0, 0.0)
                node = _Node(
                    tee["id"], tee, in_port="a", out_port="b", synthetic=True, side_item=item
                )
                chain.append(node)
                side_records.append((node, item, item_count))
                continue
            if item.kind == "tee" and item.id:
                node = self._tee_node(item.id)
                chain.append(node)
                continue
            key = self._key_for_item(item)
            native_item = self.item(
                key,
                0.0,
                0.0,
                tag=item.tag,
                attrs=self._item_attrs(item),
            )
            node = _Node(native_item["id"], native_item, in_port="in", out_port="out")
            if item.tag:
                self.tag_item[item.tag] = native_item["id"]
            if item.kind == "control_valve":
                self._make_actuator(native_item, item)
            chain.append(node)
        chain.append(end_node)

        # Resolve boundary hints against the opposite end's coordinates.
        if isinstance(start_hint, _BoundaryHint) and start_hint.node is start_node:
            if (start_node.x is None or start_node.y is None) and end_node.x is not None:
                start_node.x = start_node.x if start_node.x is not None else end_node.x
                start_node.y = start_node.y if start_node.y is not None else end_node.y
            elif start_node.x is None:
                start_node.x, start_node.y = MARGIN, self.height / 2
        if isinstance(end_hint, _BoundaryHint) and end_hint.node is end_node:
            if (end_node.x is None or end_node.y is None) and start_node.x is not None:
                end_node.x = end_node.x if end_node.x is not None else start_node.x
                end_node.y = end_node.y if end_node.y is not None else start_node.y
            elif end_node.x is None:
                end_node.x, end_node.y = self.width - MARGIN, self.height / 2
        if start_node.x is None or start_node.y is None or end_node.x is None or end_node.y is None:
            raise ValueError(f"line {line.seq}: endpoint layout is unresolved")
        start_node.x, start_node.y = self._clamp(start_node.x, start_node.y)
        end_node.x, end_node.y = self._clamp(end_node.x, end_node.y)
        if start_node.boundary:
            start_node.item["x"], start_node.item["y"] = (
                round(start_node.x, 3),
                round(start_node.y, 3),
            )
        if end_node.boundary:
            end_node.item["x"], end_node.item["y"] = round(end_node.x, 3), round(end_node.y, 3)

        polyline = self._polyline(start_node, end_node)
        intermediates = chain[1:-1]
        positions = self._positions_along(polyline, len(intermediates))
        for node, (x, y, rotation) in zip(intermediates, positions, strict=False):
            node.x, node.y = x, y
            node.item["x"], node.item["y"] = round(x, 3), round(y, 3)
            if not node.synthetic and not node.design_tee:
                node.item["rotation"] = rotation
            if node.design_tee:
                for tee_id, tee_node in self.tee_items.items():
                    if tee_node is node:
                        tee_id_for_node = tee_id
                        break
                else:  # pragma: no cover - a design tee came from the map
                    tee_id_for_node = ""
                if tee_id_for_node:
                    self._ensure_tee_ports(node)

        # Main-line pipes.
        previous = chain[0]
        for nxt in chain[1:]:
            if previous.out_port and nxt.in_port:
                self.add_pipe(previous.item_id, previous.out_port, nxt.item_id, nxt.in_port, line)
            previous = nxt

        # Tap positions for instrument balloons.
        for order, tag in tap_order:
            fraction = order / max(item_count + 1, 1)
            self._point_on(polyline, fraction)
            self.tap_targets[tag] = ("line", line.seq, str(fraction))
            self.line_tap_fraction[(line.seq, tag)] = fraction

        # Side branches: tee - valve - closure.
        for node, side_item, _ in side_records:
            if node.x is None:
                continue
            self._place_side_branch(line, node, side_item)
        self.line_node[line.seq] = chain
        self.lines_meta[self.profile.line_number(line)] = {
            "id": self.profile.line_number(line),
            "attrs": {},
        }

    def _ensure_tee_ports(self, node: _Node) -> None:
        symbol = self.native["PipeTee"]
        if len(node.item["ports"]) == len(symbol["ports"]):
            return
        node.item["ports"] = [
            {
                "name": port["name"],
                "side": port["side"],
                "dx": port["dx"],
                "dy": port["dy"],
                "nozzle_id": f"{node.item_id}-{port['name']}",
                "attrs": {},
                "node_attrs": {},
            }
            for port in symbol["ports"]
        ]

    def _make_actuator(self, valve: dict, item: Item) -> None:
        rotation = float(valve["rotation"])
        ox, oy = _rotate_point(0.0, 13.5, rotation)
        actuator_id = self.id("ControlledActuator")
        tag = f"{item.tag}-YC" if item.tag else None
        actuator = {
            "id": actuator_id,
            "dexpi_class": "ControlledActuator",
            "kind": "actuator",
            "x": round(valve["x"] + ox, 3),
            "y": round(valve["y"] + oy, 3),
            "tag": tag,
            "ports": [],
            "attrs": {"Ident": tag} if tag else {},
            "rotation": rotation,
            "mirrored": False,
            "chambers": {},
        }
        self.items.append(actuator)
        self.actuations.append({"actuator": actuator_id, "valve": valve["id"]})

    def _key_for_item(self, item: Item) -> str:
        try:
            symbol, _ = symbol_for(item)
        except UnmappedItem as error:
            raise ValueError(str(error)) from error
        if symbol is None:
            return "StraightwayValve"
        return _native_for_upstream(symbol)

    @staticmethod
    def _item_attrs(item: Item) -> dict[str, str]:
        attrs: dict[str, str] = {}
        if item.tag:
            attrs["Ident"] = item.tag
        if item.fail:
            attrs["FailPosition"] = item.fail
        if item.position:
            attrs["Position"] = item.position
        if item.set_pressure_barg is not None:
            attrs["SetPressure"] = str(item.set_pressure_barg)
        if item.basis:
            attrs["AzothBasis"] = "; ".join(
                f"{basis.rule or '-'}: {basis.reason}" for basis in item.basis
            )
        return attrs

    @staticmethod
    def _clamp(x: float, y: float, width: float, height: float) -> tuple[float, float]:
        return (max(MARGIN, min(width - MARGIN, x)), max(MARGIN, min(height - MARGIN, y)))

    def _clamp(self, x: float, y: float) -> tuple[float, float]:
        return self._clamp_impl(x, y, self.width, self.height)

    @staticmethod
    def _clamp_impl(x: float, y: float, width: float, height: float) -> tuple[float, float]:
        return (max(MARGIN, min(width - MARGIN, x)), max(MARGIN, min(height - MARGIN, y)))

    @staticmethod
    def _polyline(start: _Node, end: _Node) -> list[tuple[float, float]]:
        a = (start.x or 0.0, start.y or 0.0)
        b = (end.x or 0.0, end.y or 0.0)
        if abs(a[0] - b[0]) < 1e-6 or abs(a[1] - b[1]) < 1e-6:
            return [a, b]
        if abs(b[0] - a[0]) >= abs(b[1] - a[1]):
            return [a, (b[0], a[1]), b]
        return [a, (a[0], b[1]), b]

    @staticmethod
    def _point_on(polyline: list[tuple[float, float]], fraction: float) -> tuple[float, float]:
        total = sum(math.dist(a, b) for a, b in itertools.pairwise(polyline))
        if total <= 1e-9:
            return polyline[0]
        want = max(0.0, min(1.0, fraction)) * total
        walked = 0.0
        for a, b in itertools.pairwise(polyline):
            length = math.dist(a, b)
            if walked + length >= want and length > 0:
                t = (want - walked) / length
                return (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]))
            walked += length
        return polyline[-1]

    def _positions_along(
        self, polyline: list[tuple[float, float]], count: int
    ) -> list[tuple[float, float, float]]:
        out = []
        for index in range(count):
            fraction = (index + 1) / (count + 1)
            x, y = self._point_on(polyline, fraction)
            ahead = self._point_on(polyline, min(1.0, fraction + 0.001))
            behind = self._point_on(polyline, max(0.0, fraction - 0.001))
            out.append((x, y, _rotation_for(ahead[0] - behind[0], ahead[1] - behind[1])))
        return out

    def _place_side_branch(self, line: Line, tee_node: _Node, side_item: Item) -> None:
        if tee_node.x is None or tee_node.y is None:
            return
        role = side_item.role or ""
        up = role == "vent"
        direction = 1.0 if up else -1.0
        key = self._key_for_item(side_item)
        valve = self.item(
            key,
            tee_node.x,
            tee_node.y + direction * 24.0,
            rotation=90.0 if up else 270.0,
            attrs=self._item_attrs(side_item),
        )
        if side_item.tag:
            self.tag_item[side_item.tag] = valve["id"]
        closure = self.item(
            "BlindFlange",
            tee_node.x,
            tee_node.y + direction * 38.0,
            rotation=90.0 if up else 270.0,
        )
        branch_port = "c" if up else "d"
        self.add_pipe(tee_node.item_id, branch_port, valve["id"], "in", line)
        self.add_pipe(valve["id"], "out", closure["id"], "in", line)

    def place_nozzle_items(self) -> None:
        for equipment in self.model.equipment:
            item = self.equipment.get(equipment.tag)
            if item is None:
                continue
            for nozzle in equipment.nozzles:
                port = next((p for p in item["ports"] if p["name"] == nozzle.id), None)
                if port is None:
                    continue
                for nozzle_item in nozzle.items:
                    if nozzle_item.kind in ("tap", "thermowell"):
                        if nozzle_item.tag:
                            self.tap_targets[nozzle_item.tag] = (
                                "nozzle",
                                equipment.tag,
                                nozzle.id,
                                port["name"],
                            )
                        continue
                    if nozzle_item.kind not in ("valve", "other"):
                        continue
                    port_x = item["x"] + self._rotate_port(port, item["rotation"])[0]
                    port_y = item["y"] + self._rotate_port(port, item["rotation"])[1]
                    side = port["side"]
                    dx, dy = {
                        "west": (-1.0, 0.0),
                        "east": (1.0, 0.0),
                        "north": (0.0, 1.0),
                        "south": (0.0, -1.0),
                    }[side]
                    key = self._key_for_item(nozzle_item)
                    valve = self.item(
                        key,
                        port_x + dx * 20.0,
                        port_y + dy * 20.0,
                        rotation=_rotation_for(dx, dy),
                        attrs=self._item_attrs(nozzle_item),
                    )
                    if nozzle_item.tag:
                        self.tag_item[nozzle_item.tag] = valve["id"]
                    closure = self.item(
                        "BlindFlange",
                        port_x + dx * 34.0,
                        port_y + dy * 34.0,
                        rotation=_rotation_for(dx, dy),
                    )
                    self.add_pipe(item["id"], nozzle.id, valve["id"], "in")
                    self.add_pipe(valve["id"], "out", closure["id"], "in")

    @staticmethod
    def _rotate_port(port: dict, rotation: float) -> tuple[float, float]:
        return _rotate_point(port["dx"], port["dy"], rotation)

    def place_instruments(self, selected: set[str]) -> None:
        instruments = [
            instrument
            for instrument in self.model.instruments
            if not instrument.sheet or not selected or instrument.sheet in selected
        ]
        target_counts: dict[str, int] = {}
        for instrument in instruments:
            parsed = parse_isa_tag(instrument.tag)
            if parsed is None:
                first, succ = instrument.tag[:1], instrument.tag[1:]
            else:
                first, succ = parsed.letters[0], parsed.letters[1:]
            x = y = None
            attached_to = attached_port = tap = None
            target = self.tap_targets.get(instrument.tag)
            if instrument.at:
                x, y = instrument.at[0] * SCALE, instrument.at[1] * SCALE
            if target and target[0] == "nozzle":
                _, eq_tag, _nozzle_id, port_name = target
                equipment_item = self.equipment.get(eq_tag)
                if equipment_item:
                    port = self._port(equipment_item, port_name)
                    tx = equipment_item["x"] + port["dx"]
                    ty = equipment_item["y"] + port["dy"]
                    attached_to, attached_port = equipment_item["id"], port_name
                    x = x if x is not None else tx + 25.0
                    y = y if y is not None else ty + 25.0
                    target_counts[equipment_item["id"]] = (
                        target_counts.get(equipment_item["id"], 0) + 1
                    )
                    bump = target_counts[equipment_item["id"]] - 1
                    if not instrument.at:
                        x += 12.0 * bump
                        y += 10.0 * bump
            elif target and target[0] == "line":
                _, seq, fraction = target
                pipes = self.line_pipes.get(seq, [])
                point = self._tap_point(seq, float(fraction))
                if point:
                    x = x if x is not None else point[0] + 22.0
                    y = y if y is not None else point[1] + 25.0
                    if pipes:
                        attached_to = pipes[0]
                        tap = [round(point[0], 3), round(point[1], 3)]
                        target_counts[pipes[0]] = target_counts.get(pipes[0], 0) + 1
                        bump = target_counts[pipes[0]] - 1
                        if not instrument.at:
                            x += 10.0 * bump
                            y += 8.0 * bump
            if x is None or y is None:
                x = 60.0 + 35.0 * (len(self.bubbles) % 12)
                y = self.height - 55.0 - 25.0 * (len(self.bubbles) // 12)
            x, y = self._clamp(x, y)
            loop_id = next(
                (
                    loop.id
                    for loop in self.model.loops
                    if instrument.tag in (loop.measurement, loop.controller, *loop.final)
                ),
                None,
            )
            attrs = {}
            if instrument.note:
                attrs["Note"] = instrument.note
            if instrument.basis:
                attrs["AzothBasis"] = "; ".join(
                    f"{basis.rule or '-'}: {basis.reason}" for basis in instrument.basis
                )
            bubble = {
                "id": instrument.tag,
                "tag": instrument.tag,
                "first": first,
                "succ": succ,
                "x": round(x, 3),
                "y": round(y, 3),
                "location": "Field" if instrument.location == "field" else "CentralLocation",
                "kind": "instrument",
                "attrs": attrs,
            }
            if attached_to:
                bubble["attached_to"] = attached_to
            if attached_port:
                bubble["attached_port"] = attached_port
            if tap:
                bubble["tap"] = tap
            if loop_id:
                bubble["loop"] = loop_id
            self.bubbles.append(bubble)
            self.bubble_xy[instrument.tag] = (x, y)
            self.bubble_target[instrument.tag] = (attached_to, attached_port, tap)

        for interlock in self.model.interlocks:
            if interlock.sheet and selected and interlock.sheet not in selected:
                continue
            if interlock.at:
                x, y = interlock.at[0] * SCALE, interlock.at[1] * SCALE
            else:
                x, y = self.width * 0.72, self.height * 0.75
            x, y = self._clamp(x, y)
            bubble = {
                "id": interlock.id,
                "tag": interlock.id,
                "first": "I",
                "succ": "",
                "x": round(x, 3),
                "y": round(y, 3),
                "location": "CentralLocation",
                "kind": "interlock",
                "attrs": ({"Note": interlock.note} if interlock.note else {}),
            }
            self.bubbles.append(bubble)
            self.bubble_xy[interlock.id] = (x, y)

    def _tap_point(self, seq: str, fraction: float) -> tuple[float, float] | None:
        chain = self.line_node.get(seq)
        if not chain or chain[0].x is None or chain[-1].y is None:
            return None
        points = [(node.x, node.y) for node in chain if node.x is not None and node.y is not None]
        if len(points) < 2:
            return None
        # Approximate from the placed node positions rather than the original polyline.
        return self._point_on(points, fraction)

    def place_signals(self) -> None:
        seen: set[tuple[str, str]] = set()

        def signal(source: str, target: str | None) -> None:
            if not target or source == target:
                return
            if (source, target) in seen:
                return
            seen.add((source, target))
            self.signals.append({"id": self.id("Signal"), "source": source, "target": target})

        def resolve(tag: str) -> str | None:
            if tag in self.bubble_xy or any(b["id"] == tag for b in self.bubbles):
                return tag
            return self.tag_item.get(tag)

        def actuated(tag: str) -> bool:
            item_id = self.tag_item.get(tag)
            if item_id is None:
                return False
            return any(actuation["valve"] == item_id for actuation in self.actuations)

        def effect_target(tag: str, interlock: Interlock) -> str | None:
            if tag in self.bubble_xy:
                return tag
            item_id = self.tag_item.get(tag)
            if item_id and actuated(tag):
                return item_id
            if item_id:
                x, y = self.bubble_xy.get(interlock.id, (self.width * 0.72, self.height * 0.75))
                trip_id = f"{interlock.id}-{tag}"
                if not any(trip["id"] == trip_id for trip in self.trips):
                    self.trips.append(
                        {
                            "id": trip_id,
                            "text": f"Stop {tag}",
                            "x": round(self._clamp(x + 35.0, y - 18.0)[0], 3),
                            "y": round(self._clamp(x + 35.0, y - 18.0)[1], 3),
                        }
                    )
                return trip_id
            return None

        for loop in self.model.loops:
            signal(loop.measurement, loop.controller)
            for final in loop.final:
                signal(loop.controller, resolve(final))
        for interlock in self.model.interlocks:
            for cause in interlock.causes:
                signal(resolve(cause) or cause, interlock.id)
            for effect in interlock.effects:
                signal(interlock.id, effect_target(effect, interlock))

    def document(self) -> dict:
        selected = {self.sheet_info["number"]} if self.sheet_info.get("number") else set()
        self.place_equipment(selected)
        self.place_lines(selected)
        self.place_nozzle_items()
        self.place_instruments(selected)
        self.place_signals()
        sheet = self.sheet_info
        revisions = []
        for revision in sheet.get("revisions", []):
            revisions.append(
                {
                    "rev": revision.get("rev", ""),
                    "date": revision.get("date", ""),
                    "note": revision.get("description", ""),
                    "by": revision.get("by", ""),
                    "checked": revision.get("checked", ""),
                    "approved": revision.get("approved", ""),
                }
            )
        latest = revisions[-1] if revisions else {}
        assumptions = []
        for item in self.model.equipment:
            for basis in item.basis:
                assumptions.append(f"{basis.rule or '-'} {item.tag}: {basis.reason}")
        for line in self.model.lines:
            for basis in line.basis:
                assumptions.append(f"{basis.rule or '-'} line {line.seq}: {basis.reason}")
            for item in line.items:
                if isinstance(item, Item):
                    for basis in item.basis:
                        assumptions.append(
                            f"{basis.rule or '-'} line {line.seq} "
                            f"{item.tag or item.kind}: {basis.reason}"
                        )
        title_block = {
            "project": self.model.project,
            "title": sheet.get("title", self.model.title),
            "drawing_no": sheet.get("number", "PID-101"),
            "revision": latest.get("rev", "0"),
            "scale": "NTS",
            "date": latest.get("date", ""),
            "sheet": "1/1",
            "designer": latest.get("by", ""),
            "checker": latest.get("checked", ""),
            "reviewer": "",
            "approver": latest.get("approved", ""),
            "revisions": revisions,
        }
        doc_attrs = {
            "azoth.design.project": self.model.project,
            "azoth.design.profile": self.model.profile,
            "azoth.design.assumptions": "\n".join(assumptions),
        }
        if self.model.holds:
            doc_attrs["azoth.design.holds"] = "\n".join(self.model.holds)
            self.notes.append(
                {
                    "id": self.id("Note"),
                    "text": "HOLDS\n" + "\n".join(self.model.holds),
                    "x": 22.0,
                    "y": 24.0,
                    "number": "1",
                    "size": 2.6,
                    "about": [],
                }
            )
        document: dict[str, Any] = {
            "schema_version": 1,
            "id": sheet.get("number", "PID-101"),
            "width": round(self.width, 3),
            "height": round(self.height, 3),
            "title_block": title_block,
            "items": self.items,
            "pipes": self.pipes,
            "lines": self.lines_meta,
            "relations": [],
            "actuations": self.actuations,
            "bubbles": self.bubbles,
            "signals": self.signals,
            "trips": self.trips,
            "notes": self.notes,
            "doc_attrs": doc_attrs,
            "meta_attrs": {},
        }
        return document


@dataclass
class _BoundaryHint:
    node: _Node
    hint: Any


def project_model(model: PidModel, sheet: str | None = None, profile: Profile | None = None) -> str:
    """Return the native ``PnidDocument`` TOML for one sheet of a design."""
    profile = profile or Profile.load(model.profile)
    projector = _Projector(model, profile, sheet)
    return toml_dumps(projector.document())
