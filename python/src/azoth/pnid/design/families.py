"""Equipment families and traits: what each piece of equipment *does*, which decides the
process design rules that apply to it.

Rules attach to traits, not to equipment names. A reflux drum, a knock-out pot and a surge
drum all hold a liquid level and feed a pump, so they need the same things. Each family gives
its kinds a set of default traits; some traits are derived from the model (``feeds-pump`` from
the lines, ``light-ends`` from the fluid); and the model can add or remove a trait on one item
with ``Equipment.traits``, recording why in ``basis``.

The rules themselves are in ``references/practices/``: ``process-system.md`` (SYS),
``traits.md`` (TR), and one file per family (``columns.md``, ``vessels.md``,
``exchangers.md``, ``pumps.md``). An item whose kind has no family still gets the system
rules and the derived traits, and ``check_model`` says so, so the long tail is visible
instead of silently passed.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING

if TYPE_CHECKING:  # pragma: no cover
    from .model import Equipment
    from .rules import Context

#: Every trait, with a one-line meaning. A trait name in Equipment.traits must be one of these.
TRAITS = {
    "liquid-inventory": "holds a liquid level that must be controlled",
    "feeds-pump": "supplies a pump suction (derived from the lines)",
    "gas-space": "has a gas or vapour space whose pressure must be controlled",
    "heat-input": "is heated by steam, hot oil, fire or electricity",
    "heat-removal": "is cooled by cooling water, air or refrigerant",
    "two-fluids": "keeps two fluids at different pressures apart across a wall (exchangers)",
    "rotating": "is a rotating machine",
    "positive-displacement": "is a positive displacement machine",
    "reacting": "holds a reacting inventory",
    "hazardous": "holds a flammable or toxic inventory (derived from the fluid)",
    "light-ends": "holds a liquid that boils at ambient conditions, such as LPG (derived from the fluid)",
    "combustion": "burns fuel",
    "atmospheric-storage": "stores liquid at or near atmospheric pressure",
    "vacuum": "runs under vacuum",
    "solids": "handles solids",
    "fouling": "fouls or plugs in service",
    "two-liquid-phases": "separates two liquid phases",
    "freezing": "can freeze, solidify or turn waxy",
}


@dataclass(frozen=True)
class Family:
    id: str
    name: str
    traits: frozenset
    practice: str | None  # practice file with the family's own rules


FAMILIES = {
    f.id: f
    for f in [
        Family(
            "FAM-VSL",
            "vessels and drums",
            frozenset({"liquid-inventory", "gas-space"}),
            "vessels.md",
        ),
        Family("FAM-COL", "columns", frozenset({"liquid-inventory", "gas-space"}), "columns.md"),
        Family("FAM-HX", "heat exchangers", frozenset({"two-fluids"}), "exchangers.md"),
        Family("FAM-PMP", "pumps", frozenset({"rotating"}), "pumps.md"),
        Family(
            "FAM-RXR", "reactors", frozenset({"reacting", "liquid-inventory", "gas-space"}), None
        ),
        Family("FAM-CMP", "compressors and blowers", frozenset({"rotating"}), None),
        Family("FAM-TNK", "storage", frozenset({"atmospheric-storage", "liquid-inventory"}), None),
        Family("FAM-PKG", "vendor packages", frozenset(), None),
        Family("FAM-FRD", "fired equipment", frozenset({"combustion", "heat-input"}), None),
        Family("FAM-CLG", "cooling and refrigeration", frozenset({"liquid-inventory"}), None),
        Family("FAM-FLR", "flare and relief disposal", frozenset({"liquid-inventory"}), None),
        Family("FAM-VAC", "vacuum systems", frozenset({"vacuum", "rotating"}), None),
        Family("FAM-SOL", "solids and separation", frozenset({"solids", "fouling"}), None),
        Family("DRV", "drivers and accessories", frozenset({"rotating"}), None),
        Family("FAM-STK", "stacks and flues", frozenset(), None),
    ]
}

#: Model equipment kind -> family id. A kind missing here has no family.
FAMILY_OF_KIND = {
    "vessel": "FAM-VSL",
    "drum": "FAM-VSL",
    "sphere": "FAM-VSL",
    "column": "FAM-COL",
    "scrubber": "FAM-COL",
    "exchanger": "FAM-HX",
    "condenser": "FAM-HX",
    "reboiler": "FAM-HX",
    "air-cooler": "FAM-HX",
    "pump-centrifugal": "FAM-PMP",
    "pump-pd": "FAM-PMP",
    "reactor": "FAM-RXR",
    "compressor": "FAM-CMP",
    "blower": "FAM-CMP",
    "tank": "FAM-TNK",
    "silo": "FAM-TNK",
    "bin": "FAM-TNK",
    "package": "FAM-PKG",
    "cooling-tower": "FAM-CLG",
    "vacuum-pump": "FAM-VAC",
    "filter": "FAM-SOL",
    "dryer": "FAM-SOL",
    "conveyor": "FAM-SOL",
    "motor": "DRV",
    "turbine": "DRV",
    "agitator": "DRV",
    "boiler": "FAM-FRD",
    "stack": "FAM-STK",
}

#: Traits a kind (or a kind and type) adds to or removes from its family's defaults.
KIND_TRAITS = {
    "condenser": {"heat-removal"},
    "air-cooler": {"heat-removal", "-two-fluids"},
    "reboiler": {"heat-input"},
    "reboiler/kettle": {"heat-input", "liquid-inventory"},
    "pump-pd": {"positive-displacement"},
    "silo": {"solids", "-atmospheric-storage"},
    "bin": {"solids", "-atmospheric-storage"},
    "sphere": {"-atmospheric-storage"},
    "heater/fired": {"combustion", "heat-input"},
    # A boiler is fired equipment that also holds a water level and a steam space (the steam drum).
    "boiler": {"liquid-inventory", "gas-space"},
    "heater/electric": {"heat-input"},
    "heater/steam": {"heat-input", "two-fluids"},
}

#: Variants that change rules. The first is the default when the model gives no type.
TYPES = {
    "reboiler": ["kettle", "thermosiphon", "forced"],
    "heater": ["fired", "electric", "steam"],
}


def family_of(e: Equipment) -> Family | None:
    fid = FAMILY_OF_KIND.get(e.kind)
    return FAMILIES.get(fid) if fid else None


def variant(e: Equipment) -> str | None:
    types = TYPES.get(e.kind)
    if not types:
        return e.type
    return e.type if e.type in types else types[0]


def _apply(traits: set, changes) -> None:
    for t in changes:
        if t.startswith("-"):
            traits.discard(t[1:])
        else:
            traits.add(t)


def base_traits(e: Equipment) -> set:
    """The family defaults, adjusted for the kind and the variant. Nothing derived from the model."""
    fam = family_of(e)
    traits = set(fam.traits) if fam else set()
    _apply(traits, KIND_TRAITS.get(e.kind, ()))
    v = variant(e)
    if v:
        _apply(traits, KIND_TRAITS.get(f"{e.kind}/{v}", ()))
    return traits


def traits(ctx: Context, e: Equipment) -> set:
    """Every trait of one equipment item: family defaults, derived, then the model's overrides."""
    out = base_traits(e)
    fluid = ctx.fluids.get(e.contents)
    if fluid is not None:
        if fluid.utility:
            # Utility equipment (a condensate pot, a cooling water basin) is not process inventory.
            out -= {"gas-space"}
        if ctx.p.is_hazardous(fluid):
            out.add("hazardous")
        if "light-ends" in fluid.hazards:
            out.add("light-ends")
    for n in e.nozzles:
        nf = ctx.fluids.get(n.fluid) if n.fluid else None
        if nf is None or not nf.utility:
            continue
        if nf.phase in ("steam",):
            out.add("heat-input")
        elif nf.phase == "liquid" and e.kind in ("exchanger", "condenser"):
            out.add("heat-removal")
    if fed_pumps(ctx, e):
        out.add("feeds-pump")
    _apply(out, e.traits)
    return out


def fed_pumps(ctx: Context, e: Equipment) -> list[str]:
    """Pumps whose suction this item supplies, following lines and their branches, and stopping at
    any other equipment."""
    from .model import PUMP_KINDS

    if e.kind in PUMP_KINDS:
        return []
    seen, out = set(), []
    todo = [ln for ln in ctx.lines if ctx.endpoint(ln.from_)[:2] == ("equipment", e.tag)]
    while todo:
        ln = todo.pop()
        if id(ln) in seen:
            continue
        seen.add(id(ln))
        if ln.service in ("FL",):
            continue
        k, tag, _ = ctx.endpoint(ln.to)
        if k == "equipment":
            other = ctx.equipment.get(tag)
            if other is not None and other.kind in PUMP_KINDS and tag not in out:
                out.append(tag)
        # Branches off this line are fed from the same source, wherever the line itself ends.
        todo += ctx.lines_from_tees(ln)
    return out


def instrument_equipment(ctx: Context) -> dict:
    """Instrument tag -> set of equipment tags it measures on.

    A tap or thermowell on a nozzle measures that item. One on a line measures the equipment at
    either end of the line, so a level bridle (both ends on one vessel) and a pressure tap on an
    overhead line both count. A controller measures what its loop's measurement measures.
    """
    out: dict[str, set] = {}

    def add(tag, eq):
        if tag and eq:
            out.setdefault(tag, set()).add(eq)

    for e in ctx.m.equipment:
        for n in e.nozzles:
            for it in n.items:
                if it.kind in ("tap", "thermowell"):
                    add(it.tag, e.tag)
    for ln in ctx.lines:
        ends = [ctx.endpoint(ep) for ep in (ln.from_, ln.to)]
        eqs = [t for k, t, _ in ends if k == "equipment" and t in ctx.equipment]
        for it in ln.items:
            if it.kind in ("tap", "thermowell"):
                for t in eqs:
                    add(it.tag, t)
    for _ in range(3):  # controllers, then cascade masters
        for lp in ctx.m.loops:
            for t in out.get(lp.measurement, set()).copy():
                add(lp.controller, t)
    return out


def pressure_systems(ctx: Context) -> dict:
    """Equipment tag -> the tag of the root of its pressure system.

    Items whose relief is 'via <tag>' share one pressure system with that item: nothing can isolate
    them from each other, so one relief valve and one pressure controller can serve them all.
    """
    root = {}
    for e in ctx.m.equipment:
        cur, hops = e, 0
        while (cur.relief or "").startswith("via ") and hops < 10:
            nxt = ctx.equipment.get(cur.relief[4:].strip())
            if nxt is None:
                break
            cur, hops = nxt, hops + 1
        root[e.tag] = cur.tag
    return root
