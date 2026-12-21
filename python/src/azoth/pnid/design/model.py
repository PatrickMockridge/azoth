"""The P&ID model: the single source of truth for drawings, lists and DEXPI.

A model describes the plant's topology and data. It holds no coordinates
beyond each equipment item's sheet and grid slot. Claude writes it as TOML. The
sheets, the lists and the DEXPI file are all generated from it, and
``check_model`` checks it against the engineering practices in
``references/practices/``.

Units: sizes in inches, pressures in barg, temperatures in degrees C.

Topology
--------
A **line** is one line number. It runs from ``from`` to ``to`` in the direction
of flow and carries an ordered list of **items**. In-line items, such as valves,
reducers, the control valve, strainers and tees, sit in the flow path in order.
These are *side* items, placed by position but off the flow path:

- items with role ``bleed``, ``drain``, ``vent``, ``test`` or ``root``
- instrument ``tap`` and ``thermowell`` items

Line endpoints:

=================  ===========================================================
``"V-101:N2"``      nozzle ``N2`` of equipment ``V-101``
``"tee:T3"``        the tee item with id ``T3`` on another line (a branch)
``"bl:..."``        battery limit, with the far end described
``"utility:LPS"``   a utility header
``"open:..."``      an open end: atmosphere, a drain hub, a funnel
=================  ===========================================================

A **bypass** is its own small line from one tee to another on the same line.
Items mounted straight on a nozzle, such as a drain valve and its cap or a
level gauge tap, go in ``Nozzle.items``.

Layout hints
------------
A few fields say *where* things go on the sheet, never *what* they are:

- ``Equipment.at``, ``Equipment.box`` and ``Equipment.slot``
- ``Nozzle.side`` and ``Nozzle.pos``
- ``Line.layout``
- ``Instrument.at``

They are in sheet units: an ANSI D sheet is 3400 x 2200, 100 units to the inch.
Claude places the equipment and pins what matters; the sheet builder places
everything else. Layout hints never change the engineering checks.

Judgment is recorded, not implied: any item, line or equipment can carry a
``basis`` list. A basis naming a practice rule ID tells ``check_model`` the
departure from that rule is deliberate, and it appears in the assumptions
register.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, field_validator

from azoth._toml import dumps as toml_dumps

SCHEMA_VERSION = "0.1"


class _M(BaseModel):
    model_config = ConfigDict(extra="forbid", populate_by_name=True)


Hazard = Literal[
    "flammable",
    "toxic",
    "corrosive",
    "hot",
    "cryogenic",
    "asphyxiant",
    "high-pressure",
    "light-ends",
]
Phase = Literal["liquid", "gas", "vapor", "two-phase", "slurry", "steam", "condensate"]

ItemKind = Literal[
    "valve",
    "check_valve",
    "control_valve",
    "psv",
    "rupture_disc",
    "reducer",
    "spec_break",
    "strainer",
    "steam_trap",
    "blind",
    "tap",
    "thermowell",
    "flow_element",
    "sight_glass",
    "restriction_orifice",
    "tee",
    "cap",
    "plug",
    "hose_connection",
    "flame_arrester",
    "expansion_joint",
    "static_mixer",
    "desuperheater",
    "silencer",
    "rotary_valve",
    "other",
]
Role = Literal["block", "bypass", "throttle", "bleed", "drain", "vent", "test", "root", "sample"]
Position = Literal["NO", "NC", "LO", "LC", "CSO", "CSC"]
Fail = Literal["FO", "FC", "FL", "FI"]
End = Literal["plug", "cap", "blind", "closed", "open", "hub", "sample"]
Location = Literal["field", "panel", "aux-panel", "dcs", "plc", "sis"]
EquipmentKind = Literal[
    "vessel",
    "drum",
    "column",
    "reactor",
    "tank",
    "exchanger",
    "reboiler",
    "condenser",
    "air-cooler",
    "pump-centrifugal",
    "pump-pd",
    "compressor",
    "blower",
    "filter",
    "heater",
    "agitator",
    "package",
    "sphere",
    "scrubber",
    "cooling-tower",
    "vacuum-pump",
    "turbine",
    "motor",
    "silo",
    "bin",
    "conveyor",
    "dryer",
    "boiler",
    "stack",
    "other",
]

#: Roles whose items hang off the line instead of sitting in the flow path.
SIDE_ROLES = frozenset({"bleed", "drain", "vent", "test", "root", "sample"})
#: Kinds that are always off the flow path.
SIDE_KINDS = frozenset({"tap", "thermowell"})
#: Equipment that contains pressure and so needs a relief path, vents and drains.
VESSEL_KINDS = frozenset(
    {
        "vessel",
        "drum",
        "column",
        "reactor",
        "tank",
        "exchanger",
        "reboiler",
        "condenser",
        "sphere",
        "scrubber",
        "boiler",
    }
)
PUMP_KINDS = frozenset({"pump-centrifugal", "pump-pd"})


Direction = Literal["left", "right", "up", "down"]
Point = tuple[float, float]
Status = Literal["confirmed", "derived", "proposed"]


def _point_from_toml(value: Any) -> Any:
    """A layout point as written in TOML: {x = ...}, {y = ...}, or [x, y]."""
    if isinstance(value, dict):
        return (value.get("x"), value.get("y"))
    return value


def _point_to_toml(value: Any) -> Any:
    if value is None:
        return None
    x, y = value
    table: dict[str, float] = {}
    if x is not None:
        table["x"] = x
    if y is not None:
        table["y"] = y
    return table


class LineLayout(_M):
    """Where a line runs on its sheet. Every field is optional."""

    start: tuple[float | None, float | None] | None = Field(
        None,
        description="Sheet point for a bl:, utility: or open: start; an omitted coordinate is taken from "
        "the other end, so {x = 240} lines up with the nozzle it feeds",
    )
    start_dir: Direction | None = Field(None, description="Direction the line leaves its start")
    end: tuple[float | None, float | None] | None = Field(
        None,
        description="Sheet point for a bl:, utility: or open: end; an omitted coordinate is taken from the other end",
    )
    end_dir: Direction | None = Field(
        None,
        description="Direction the line arrives at its end, e.g. 'right' "
        "for a line running rightwards off the sheet",
    )
    via: list[tuple[float | None, float | None]] = Field(
        [], description="Waypoints; an omitted x or y keeps the current one (a band or a corridor)"
    )

    @field_validator("start", "end", mode="before")
    @classmethod
    def _start_end_point(cls, value: Any) -> Any:
        return _point_from_toml(value)

    @field_validator("via", mode="before")
    @classmethod
    def _via_points(cls, value: Any) -> Any:
        if isinstance(value, list):
            return [_point_from_toml(item) for item in value]
        return value

    pin: dict[str, float] = Field(
        {}, description="Item id or tag -> distance along the line from its start"
    )
    branch: dict[str, Direction] = Field(
        {},
        description="Item id or tag -> the way its small branch points (a vent, drain, bleed or instrument "
        "tap). Only needed to overrule the builder, which already turns a branch away from "
        "another line; the direction must be square to the run",
    )
    flip: bool | Literal["horizontal", "vertical"] = Field(
        False,
        description="Put actuators and side items on the other side of the run (default: above a "
        "horizontal run, left of a vertical one); 'vertical' or 'horizontal' flips only those runs",
    )


class Basis(_M):
    """Why a judgment was made, or why a practice rule does not apply here."""

    rule: str | None = Field(
        None, description="Practice rule ID this decision departs from or relies on, e.g. CV-02"
    )
    reason: str


class Fluid(_M):
    id: str
    name: str
    phase: Phase
    hazards: list[Hazard] = Field(
        [],
        description="'light-ends' marks a liquid that boils at ambient "
        "temperature and atmospheric pressure, such as LPG: its drains "
        "need two valves (TR-13)",
    )
    utility: bool = False


class Item(_M):
    kind: ItemKind
    id: str | None = Field(None, description="Needed for tees, which other lines connect to")
    tag: str | None = Field(
        None, description="ISA tag for instrumented items: FV-101, PSV-101, FE-201, RO-101"
    )
    type: str | None = Field(
        None,
        description="Valve body (gate, globe, ball, butterfly, plug, diaphragm, needle, knife-gate, pinch, angle, "
        "three-way, dbb, arc); check valve (swing, lift, piston, ball, dual-plate, nozzle, stop-check); "
        "reducer (concentric, eccentric); strainer (temporary, y, basket); "
        "blind (spectacle, spade, spacer, blind-flange); flow element (orifice, magnetic, coriolis, vortex, venturi, ultrasonic, turbine, thermal); "
        "trap (ft, ib, td, thermostatic). The full list is azoth/pnid/design/symbol_map.py",
    )
    role: Role | None = None
    size: float | None = Field(
        None, description="Inches. For a reducer: the size after it, in flow direction"
    )
    spec: str | None = Field(None, description="For a spec_break: the piping class after the break")
    position: Position | None = None
    fail: Fail | None = None
    sis: bool = False
    root: str | None = Field(
        None, description="For a tap: the root valve body, e.g. gate, ball, needle"
    )
    second_tap: bool = Field(
        False,
        description="For a tap: the second impulse connection of a differential "
        "instrument tapped elsewhere (a DP level or flow transmitter). It draws a root valve "
        "and an impulse lead to the balloon drawn at the first tap, not a second balloon",
    )
    integral_strainer: bool = False
    end: End | None = Field(
        None, description="For vents, drains and bleeds: how the open end is closed off"
    )
    double: bool = Field(
        False,
        description="For vents, drains and bleeds: two valves in series, as light-ends "
        "service needs (TR-13)",
    )
    set_pressure_barg: float | None = None
    note: str | None = None
    basis: list[Basis] = []
    origin: str | None = Field(
        None, description="Set by code: the template or elaborate rule that added it"
    )
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )

    @property
    def in_path(self) -> bool:
        return self.kind not in SIDE_KINDS and self.role not in SIDE_ROLES


class Nozzle(_M):
    id: str
    service: str | None = Field(
        None,
        description="inlet, outlet, suction, discharge, vent, drain, relief, instrument, manway ...",
    )
    name: str | None = Field(
        None,
        description="What the connection is, in words, when the equipment has several "
        "of one kind: 'pilot gas', 'main burner gas'. Off-page connectors name it after the "
        "equipment, so the reader can tell the lines apart",
    )
    size: float | None = None
    side: Direction | None = Field(
        None, description="Layout: which face of the equipment; 'up' is the top head"
    )
    pos: float | None = Field(
        None, description="Layout: 0..1 along that face (left to right, or top to bottom)"
    )
    entry_anchor: str | None = Field(
        None,
        description="Symbol anchor for the shell penetration when the nozzle turns between its flange and the vessel",
    )
    tray: int | None = Field(
        None, description="Columns: the tray the nozzle serves, counted from the top (COL-02)"
    )
    fluid: str | None = Field(
        None,
        description="Fluid on this nozzle's side (coil, jacket, tube side) when it is not the main contents",
    )
    items: list[Item] = []
    origin: str | None = Field(
        None, description="Set by code: the template or elaborate rule that added it"
    )
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )


class Equipment(_M):
    tag: str
    kind: EquipmentKind
    type: str | None = Field(
        None,
        description="Variant within the kind, which changes the practice rules: "
        "reboiler kettle | thermosiphon | forced; heater fired | "
        "electric | steam. See azoth/pnid/design/families.py",
    )
    name: str
    symbol: str | None = Field(None, description="Symbol library id; defaults by kind")
    contents: str | None = Field(None, description="Fluid id of the main contents")
    design_p_barg: float | None = None
    design_t_c: float | None = None
    design_p2_barg: float | None = Field(
        None,
        description="Exchangers: design pressure of the second side, the "
        "one whose nozzles carry their own fluid (TR-07)",
    )
    material: str | None = None
    size: str | None = Field(
        None, description="Free text: '2.4 m ID x 4.0 m T/T', '25 m3/h @ 45 m'"
    )
    driver: str | None = Field(None, description="e.g. 'motor 15 kW'")
    nozzles: list[Nozzle] = []
    relief: str | None = Field(None, description="'PSV-101', 'via V-102' or 'none: <reason>'")
    min_flow_risk: bool = Field(
        False, description="Pumps: can the process throttle it below minimum flow?"
    )
    seal_plan: str | None = Field(
        None,
        description="Pumps and compressors: the seal arrangement, e.g. 'API 682 Plan 53A' (TR-09)",
    )
    traits: list[str] = Field(
        [],
        description="Override the traits the family gives this item: 'feeds-pump' adds "
        "one, '-liquid-inventory' removes one. Record why in basis. "
        "See azoth/pnid/design/families.py",
    )
    sheet: str | None = None
    slot: str | None = Field(None, description="Coarse grid zone on its sheet, e.g. C3")
    at: Point | None = Field(
        None, description="Layout: sheet point for the equipment centre (overrides slot)"
    )
    box: Point | None = Field(None, description="Layout: width and height to draw it at")
    notes: list[str] = []
    basis: list[Basis] = []
    origin: str | None = Field(None, description="Set by code: the template that added it")
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )

    def nozzle(self, nid: str) -> Nozzle | None:
        return next((n for n in self.nozzles if n.id == nid), None)


class Use(BaseModel):
    """A template call: ``{"use": "cv_station", "tag": "LV-101", "fail": "FC"}``.

    In a line's ``items`` it expands to items (and sometimes extra lines, such
    as a bypass). In ``assemblies`` it expands to equipment, lines and
    instruments. ``azoth.pnid.design.templates`` documents each template's options.
    """

    model_config = ConfigDict(extra="allow")
    use: str


class Line(_M):
    seq: str = Field(description="Sequence number; unique in the set")
    size: float
    service: str
    spec: str
    insulation: str | None = None
    fluid: str
    from_: str = Field(alias="from")
    to: str
    items: list[Item | Use] = []
    sheet: str | None = Field(
        None,
        description="Sheet for a line with no equipment at either end; otherwise "
        "a line's sheets follow its ends",
    )
    flow_arrow: bool = Field(
        True,
        description="False for a line with no net flow, such as a water column or "
        "level bridle connection: it is drawn without a flow arrowhead",
    )
    sheet_break: str | None = Field(
        None,
        description="For a line whose ends are on two sheets: the item id or tag "
        "after which it leaves the first sheet, or 'start'. Default: "
        "every item stays on the 'from' sheet",
    )
    layout: LineLayout = LineLayout()
    continued: LineLayout = Field(
        LineLayout(),
        description="Layout of the part on the 'to' sheet, for a line that "
        "crosses sheets: its 'start' is where the off-page "
        "connector goes",
    )
    notes: list[str] = []
    basis: list[Basis] = []
    origin: str | None = Field(None, description="Set by code: the template that added it")
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )


class Instrument(_M):
    tag: str
    location: Location = "dcs"
    sis: bool = False
    service: str | None = None
    alarms: list[str] = Field([], description="e.g. ['H', 'HH', 'L']")
    function: str | None = Field(
        None,
        description="Computing function of a relay or function block (Y), "
        "drawn in a small box on the balloon per ISA-5.1: '<' low select, "
        "'>' high select, 'X' multiply, '÷' divide, 'Σ' sum, 'f(x)' characteriser",
    )
    at: Point | None = Field(
        None, description="Layout: balloon centre for an instrument with no process tap"
    )
    mounted_on: str | None = Field(
        None,
        description="Tag of the valve this instrument is fitted to, such as a "
        "position switch (ZSC, ZSO) on a shutoff valve. Give 'at' straight above or "
        "below the valve: a short solid line joins the balloon to the valve body",
    )
    sheet: str | None = Field(
        None,
        description="Sheet for an instrument with no process tap; default: its measurement's sheet",
    )
    note: str | None = None
    basis: list[Basis] = []
    origin: str | None = Field(
        None, description="Set by code: the template or elaborate rule that added it"
    )
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )


class Loop(_M):
    id: str
    kind: Literal[
        "simple", "cascade", "ratio", "split-range", "selector", "feedforward", "on-off"
    ] = "simple"
    measurement: str
    controller: str
    final: list[str] = Field(description="Tags of final elements: control valves, VFDs, dampers")
    master: str | None = Field(None, description="Loop id whose output is this loop's setpoint")
    offpage: dict[str, Point] = Field(
        {},
        description="Layout: where the signal off-page connector goes beside an "
        "instrument or valve whose partner is on another sheet, by its tag, "
        "or by connector name 'A>B:to' / 'A>B:from' for one connector alone",
    )
    note: str | None = None
    basis: list[Basis] = []
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )


class Interlock(_M):
    id: str
    causes: list[str]
    effects: list[str]
    sis: bool = False
    note: str | None = None
    sheet: str | None = Field(
        None, description="Sheet for the interlock; default: its first cause's sheet"
    )
    at: Point | None = Field(None, description="Layout: centre of the interlock diamond")
    offpage: dict[str, Point] = Field(
        {},
        description="Layout: signal off-page connector positions by local tag, "
        "or by connector name ('CAUSE>I-1:from', 'I-1>EFFECT:to') for one connector alone",
    )
    status: Status | None = Field(
        None, description="Provenance: derived from a flowsheet, proposed by a rule, or confirmed"
    )


class Revision(_M):
    rev: str
    date: str
    description: str
    by: str = ""
    checked: str = ""
    approved: str = ""


class Sheet(_M):
    number: str = Field(description="Drawing number, e.g. P&ID-101")
    title: str
    revisions: list[Revision] = []
    status: str = Field("NOT FOR CONSTRUCTION", description="Issue status shown in the title block")


class PidModel(_M):
    schema_version: Literal["0.1"] = SCHEMA_VERSION
    project: str
    title: str
    profile: str = "isa-ansi-d"
    fluids: list[Fluid] = []
    equipment: list[Equipment] = []
    lines: list[Line] = []
    instruments: list[Instrument] = []
    loops: list[Loop] = []
    interlocks: list[Interlock] = []
    sheets: list[Sheet] = []
    notes: list[str] = []
    holds: list[str] = []
    assemblies: list[Use] = Field(
        [], description="Template calls that add equipment and lines: pump_set, vessel_basics ..."
    )
    legend: bool | None = Field(
        None, description="Draw the legend sheet; default: when there is more than one sheet"
    )

    @property
    def expanded(self) -> bool:
        return not self.assemblies and not any(
            isinstance(it, Use) for ln in self.lines for it in ln.items
        )


def load_raw(path) -> PidModel:
    """The model as written, with template calls not yet expanded."""
    with Path(path).open(encoding="utf-8") as handle:
        return PidModel.model_validate(tomllib.loads(handle.read()))


def load(path, profile=None) -> PidModel:
    """The model with every template call expanded: what the checks and sheets use."""
    from .templates import expand

    return expand(load_raw(path), profile)


def status_of(obj: Any) -> str:
    """The provenance of one design object: explicit, or inferred from its origin."""
    explicit = getattr(obj, "status", None)
    if explicit:
        return explicit
    origin = getattr(obj, "origin", None) or ""
    if origin.startswith("flowsheet:"):
        return "derived"
    if origin.startswith("elaborate:"):
        return "proposed"
    return "confirmed"


def mark_proposed(model: PidModel) -> None:
    """Mark every rule-added object without an explicit status as proposed."""
    for equipment in model.equipment:
        objects = [equipment, *equipment.nozzles]
        for nozzle in equipment.nozzles:
            objects.extend(nozzle.items)
        for obj in objects:
            if (obj.origin or "").startswith("elaborate:") and obj.status is None:
                obj.status = "proposed"
    for line in model.lines:
        objects = [line, *[it for it in line.items if isinstance(it, Item)]]
        for obj in objects:
            if (obj.origin or "").startswith("elaborate:") and obj.status is None:
                obj.status = "proposed"
    for instrument in model.instruments:
        if (instrument.origin or "").startswith("elaborate:") and instrument.status is None:
            instrument.status = "proposed"


def to_toml(model: PidModel) -> str:
    """The model as a TOML document, with template calls not yet expanded."""
    document = model.model_dump(by_alias=True, exclude_none=True)
    for key in ("lines",):
        for line in document.get(key, []):
            for layout_key in ("layout", "continued"):
                layout = line.get(layout_key)
                if not isinstance(layout, dict):
                    continue
                for point_key in ("start", "end"):
                    if point_key in layout:
                        layout[point_key] = _point_to_toml(layout[point_key])
                if "via" in layout:
                    layout["via"] = [_point_to_toml(point) for point in layout["via"]]
    return toml_dumps(document)


if __name__ == "__main__":
    if len(sys.argv) == 2:
        print(to_toml(load_raw(sys.argv[1])), end="")
    else:
        print("usage: python -m azoth.pnid.design.model MODEL.toml", file=sys.stderr)
        sys.exit(2)
