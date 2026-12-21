"""Which library symbol draws each model item, instrument and sheet element.

The sheet builder draws only what this module maps, and check_drawing uses the
same map to confirm that what was drawn matches the model. Every item ``type``
that a model may use must appear here. check_model reports any that does not,
so an unknown type is caught before drawing, not silently drawn as something
else.
"""

from __future__ import annotations

from .model import Instrument, Item

# Manual valve bodies. On a P&ID a manual valve is drawn as its body alone: manual operation is
# the default, so a handwheel or lever is never drawn for it. The handwheel, lever and motor
# symbols stay in the library for the exceptions that are drawn (gear or chain operators on
# large valves, motor-operated valves), which are not modelled yet.
VALVE_BODIES = {
    "gate": ("valves/bodies/gate", None),
    "globe": ("valves/bodies/globe", None),
    "ball": ("valves/bodies/ball", None),
    "butterfly": ("valves/bodies/butterfly", None),
    "plug": ("valves/bodies/plug", None),
    "diaphragm": ("valves/bodies/diaphragm", None),
    "needle": ("valves/bodies/needle", None),
    "knife-gate": ("valves/bodies/knife-gate", None),
    "pinch": ("valves/bodies/pinch", None),
    "angle": ("valves/bodies/angle", None),
    "three-way": ("valves/bodies/three-way", None),
    "dbb": ("valves/dbb-integral", None),
    "arc": ("valves/bodies/globe", None),  # automatic recirculation valve: self-acting
    # Self-contained regulator (PCV): senses the process itself, no signal, no fail position.
    "regulator": ("valves/regulator-self-contained", None),
}
DEFAULT_VALVE = "gate"

CONTROL_ACTUATOR = "valves/actuators/diaphragm"

CHECK_VALVES = {
    "swing": "valves/check",
    "dual-plate": "valves/check",
    "nozzle": "valves/check",
    "lift": "valves/check-lift",
    "piston": "valves/check-lift",
    "ball": "valves/check-lift",
    "stop-check": "valves/stop-check",
}

BY_KIND_TYPE = {
    "reducer": {
        "concentric": "fittings/reducer-concentric",
        "eccentric": "fittings/reducer-eccentric",
        "eccentric-fob": "fittings/reducer-eccentric-fob",
        None: "fittings/reducer-concentric",
    },
    "strainer": {
        "y": "fittings/strainer",
        "basket": "fittings/strainer-basket",
        "temporary": "fittings/strainer-temporary",
        None: "fittings/strainer",
    },
    "blind": {
        "spectacle": "fittings/spectacle-blind",
        "spade": "fittings/spectacle-blind",
        "spacer": "fittings/spectacle-blind",
        "blind-flange": "fittings/blind-flange",
        None: "fittings/spectacle-blind",
    },
    "flow_element": {
        "orifice": "instruments/orifice-plate",
        "magnetic": "instruments/flowmeter-magnetic",
        "coriolis": "instruments/flowmeter-coriolis",
        "vortex": "instruments/flowmeter-vortex",
        "venturi": "instruments/flowmeter-venturi",
        "ultrasonic": "instruments/flowmeter-ultrasonic",
        "turbine": "instruments/flowmeter-turbine",
        "thermal": "instruments/flowmeter-thermal",
        None: "instruments/orifice-plate",
    },
    "steam_trap": {
        "ft": "fittings/steam-trap",
        "ib": "fittings/steam-trap",
        "td": "fittings/steam-trap",
        "thermostatic": "fittings/steam-trap",
        None: "fittings/steam-trap",
    },
}
BY_KIND = {
    "psv": "valves/relief-psv",
    "rupture_disc": "valves/rupture-disc",
    "spec_break": "fittings/spec-break",
    "thermowell": "instruments/thermowell",
    "sight_glass": "fittings/sight-glass",
    "restriction_orifice": "fittings/restriction-orifice",
    "cap": "fittings/cap",
    "plug": "fittings/plug",
    "hose_connection": "fittings/hose-connection",
    "flame_arrester": "fittings/flame-arrester",
    "expansion_joint": "fittings/expansion-joint",
    "static_mixer": "fittings/static-mixer",
    "desuperheater": "fittings/desuperheater",
    "silencer": "fittings/silencer",
    "rotary_valve": "fittings/rotary-valve",
}

#: Kinds drawn as something other than a library symbol on the line.
NOT_A_SYMBOL = {
    "tee": "junction on the line",
    "tap": "instrument balloon on a lead",
    "other": "free text note",
}

#: How a vent, drain or bleed valve's open end is closed.
END_CLOSURES = {
    "plug": "fittings/plug",
    "cap": "fittings/cap",
    "blind": "fittings/blind-flange",
    "hub": "fittings/drain-funnel",
    "sample": "fittings/sample-point",
    "closed": None,
    "open": None,
}

BALLOONS = {
    "field": "instruments/bubble-field",
    "panel": "instruments/bubble-panel",
    "aux-panel": "instruments/bubble-aux-panel",
    "dcs": "instruments/bubble-dcs",
    "plc": "instruments/bubble-plc",
    "sis": "instruments/bubble-sis",
}

SHEET = {
    "offpage": "sheet/offpage",
    "offpage-utility": "sheet/offpage-utility",
    "offpage-signal": "sheet/offpage-signal",
    "battery-limit": "sheet/battery-limit",
    "tie-in": "sheet/tie-in",
    "interlock": "instruments/interlock",
    "positioner": "valves/accessories/positioner",
}


class UnmappedItem(KeyError):
    pass


def symbol_for(item: Item) -> tuple[str | None, str | None]:
    """(body symbol, actuator symbol or None) for an item; (None, None) for kinds not drawn as a symbol.

    Raises UnmappedItem when the item's type has no symbol.
    """
    k, t = item.kind, item.type
    if k in NOT_A_SYMBOL:
        return None, None
    if k == "valve":
        if (t or DEFAULT_VALVE) not in VALVE_BODIES:
            raise UnmappedItem(f"no symbol for valve type '{t}'; known: {sorted(VALVE_BODIES)}")
        return VALVE_BODIES[t or DEFAULT_VALVE]
    if k == "control_valve":
        body = t or "globe"
        if body not in VALVE_BODIES or VALVE_BODIES[body][0].startswith("valves/dbb"):
            raise UnmappedItem(f"no control valve body for type '{t}'")
        return VALVE_BODIES[body][0], CONTROL_ACTUATOR
    if k == "check_valve":
        if (t or "swing") not in CHECK_VALVES:
            raise UnmappedItem(
                f"no symbol for check valve type '{t}'; known: {sorted(CHECK_VALVES)}"
            )
        return CHECK_VALVES[t or "swing"], None
    if k in BY_KIND_TYPE:
        table = BY_KIND_TYPE[k]
        if t not in table:
            raise UnmappedItem(
                f"no symbol for {k} type '{t}'; known: {sorted(x for x in table if x)}"
            )
        return table[t], None
    if k in BY_KIND:
        return BY_KIND[k], None
    raise UnmappedItem(f"no symbol for item kind '{k}'")


def balloon_for(instrument: Instrument) -> str:
    if instrument.sis:
        return BALLOONS["sis"]
    return BALLOONS[instrument.location]


def all_symbol_ids() -> set[str]:
    """Every symbol id this map can produce, for the library test."""
    ids = (
        set(BY_KIND.values())
        | set(CHECK_VALVES.values())
        | set(BALLOONS.values())
        | set(SHEET.values())
    )
    ids |= {v for v in END_CLOSURES.values() if v}
    for body, act in VALVE_BODIES.values():
        ids.add(body)
        if act:
            ids.add(act)
    ids.add(CONTROL_ACTUATOR)
    for table in BY_KIND_TYPE.values():
        ids |= set(table.values())
    return ids
