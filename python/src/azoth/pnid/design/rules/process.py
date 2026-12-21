"""The ``auto`` process design rules: system (SYS), trait (TR) and family (COL, PMP) rules.

The documents in ``references/practices/`` (``process-system.md``, ``traits.md``,
``columns.md``, ``pumps.md``) are the specification; this module implements them. Traits come
from ``azoth.pnid.design.families``.
"""

from __future__ import annotations

from azoth.pnid.design.families import (
    TRAITS,
    family_of,
    fed_pumps,
    instrument_equipment,
    pressure_systems,
    traits,
)
from azoth.pnid.design.isa import parse_isa_tag
from azoth.pnid.design.model import VESSEL_KINDS

from . import Context, is_block, rule

RELIEF_KINDS = {"psv", "rupture_disc"}


def _letters(tag):
    p = parse_isa_tag(tag or "")
    return p.letters if p else ""


def _variable(tag):
    """The measured variable letter(s): 'PD' for a differential pressure, else the first letter."""
    letters = _letters(tag)
    return "PD" if letters.startswith("PD") else letters[:1]


class _Index:
    """Traits and instrument associations, worked out once per check run."""

    def __init__(self, ctx: Context):
        self.ctx = ctx
        self.traits = {e.tag: traits(ctx, e) for e in ctx.m.equipment}
        self.meas = instrument_equipment(ctx)
        self.system = pressure_systems(ctx)

    def instruments_on(self, tag, variable=None):
        out = [t for t, eqs in self.meas.items() if tag in eqs]
        if variable:
            out = [t for t in out if _variable(t) == variable]
        return out

    def controlled(self, tags, variable):
        """True when a loop measures `variable` on any of these equipment items."""
        for lp in self.ctx.m.loops:
            if _variable(lp.measurement) == variable and self.meas.get(lp.measurement, set()) & set(
                tags
            ):
                return True
        return False


_CACHE: dict = {}


def _ix(ctx: Context) -> _Index:
    ix = _CACHE.get(id(ctx))
    if ix is None or ix.ctx is not ctx:
        _CACHE.clear()
        ix = _CACHE[id(ctx)] = _Index(ctx)
    return ix


def _process_equipment(ctx):
    for e in ctx.m.equipment:
        f = ctx.fluids.get(e.contents)
        if f is not None and f.utility:
            continue
        yield e


# =========================================================== system (SYS)


@rule("SYS-01")
def inventory_controlled(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "liquid-inventory" in ix.traits[e.tag] and not ix.controlled([e.tag], "L"):
            yield (
                (
                    "liquid level is not controlled: add a level loop on it, or record which controller "
                    "holds this inventory (basis SYS-01)"
                ),
                e.tag,
                (e,),
            )
    groups: dict[str, list] = {}
    for e in _process_equipment(ctx):
        if e.kind in VESSEL_KINDS:
            groups.setdefault(ix.system[e.tag], []).append(e)
    for root, members in groups.items():
        if not any("gas-space" in ix.traits[m.tag] for m in members):
            continue
        tags = [m.tag for m in members]
        if not ix.controlled(tags, "P"):
            names = ", ".join(tags)
            yield (
                (
                    f"pressure is not controlled anywhere in this pressure system ({names}): add a pressure "
                    f"loop and name the scheme, or record which controller holds it (basis SYS-01)"
                ),
                root,
                tuple(members),
            )


@rule("SYS-05")
def trips_complete(ctx: Context):
    for il in ctx.m.interlocks:
        w = f"interlock {il.id}"
        if not il.causes or not il.effects:
            yield "a trip needs at least one cause and one effect", w, (il,)
        if not il.sis:
            continue
        for t in il.causes:
            inst = ctx.instruments.get(t)
            if inst is not None and not (inst.sis or inst.location == "sis"):
                yield (
                    f"cause {t} is a control system instrument; a safety trip needs its own sensor",
                    w,
                    (il,),
                )
        for t in il.effects:
            it = ctx.item_tags.get(t)
            if it is not None and it.kind in ("control_valve", "valve") and not it.sis:
                yield (
                    f"effect {t} is a control valve; a safety trip needs its own final element",
                    w,
                    (il,),
                )


@rule("SYS-06")
def products_sampled(ctx: Context):
    for ln in ctx.lines:
        f = ctx.fluid(ln)
        if f is None or f.utility or not ln.to.startswith("bl:"):
            continue
        if ln.from_.startswith(("bl:", "utility:")):
            continue
        branches = ctx.lines_from_tees(ln)
        sampled = any(
            it.role == "sample" or it.end == "sample" for x in [ln, *branches] for it in x.items
        )
        if not sampled:
            yield (
                "a product leaves the battery limit with no sample point on it",
                ctx.where(ln),
                (ln,),
            )


# =========================================================== traits (TR)


@rule("TR-01", "warning")
def level_alarms(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "liquid-inventory" not in ix.traits[e.tag]:
            continue
        tags = ix.instruments_on(e.tag, "L")
        alarms = {a for t in tags if t in ctx.instruments for a in ctx.instruments[t].alarms}
        missing = [a for a in ("H", "L") if a not in alarms]
        if missing:
            yield f"level has no {' or '.join(missing)} alarm", e.tag, (e,)
        if not any(_letters(t).startswith("LG") for t in tags):
            yield "no local level gauge (LG)", e.tag, (e,)


def _low_low(ctx, tag):
    inst = ctx.instruments.get(tag)
    letters = _letters(tag)
    return letters.startswith("L") and (
        ("LL" in letters[1:]) or (inst is not None and "LL" in inst.alarms)
    )


@rule("TR-02")
def pump_low_level_trip(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        pumps = fed_pumps(ctx, e)
        if not pumps or "-feeds-pump" in e.traits:
            continue
        lows = {t for t in ix.instruments_on(e.tag, "L") if _low_low(ctx, t)}
        tripped = set()
        for il in ctx.m.interlocks:
            if lows & set(il.causes):
                tripped |= set(il.effects)
        missing = [p for p in pumps if p not in tripped]
        if missing:
            yield (
                (
                    f"no low-low level trip of {', '.join(missing)}: a pump that loses suction runs dry and "
                    f"its seal fails, releasing the inventory. Add the trip, or record why not (basis TR-02)"
                ),
                e.tag,
                (e,),
            )


def _medium_lines(ctx, e, phases):
    """Lines to or from nozzles of `e` that carry a utility fluid of one of these phases."""
    out = []
    for n in e.nozzles:
        nf = ctx.fluids.get(n.fluid) if n.fluid else None
        if nf is None or not nf.utility or nf.phase not in phases:
            continue
        for ln in ctx.lines:
            for ep in (ln.from_, ln.to):
                if ctx.endpoint(ep)[:3] == ("equipment", e.tag, n.id):
                    out.append((n, ln))
    return out


def _heat_valves(ctx, e):
    return [
        it
        for _, ln in _medium_lines(ctx, e, ("steam", "condensate"))
        for it in ln.items
        if it.kind == "control_valve" and it.tag
    ]


@rule("TR-04")
def heat_input_controlled(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "heat-input" not in ix.traits[e.tag] or "combustion" in ix.traits[e.tag]:
            continue
        valves = [it for it in _heat_valves(ctx, e) if not it.sis]
        if not valves:
            yield "heat input has no control valve", e.tag, (e,)
            continue
        ok = False
        for it in valves:
            for lp in ctx.m.loops:
                if it.tag not in lp.final:
                    continue
                if _variable(lp.measurement) in ("T", "A", "P", "L"):
                    ok = True
                master = ctx.loops.get(lp.master) if lp.master else None
                if master is not None and _variable(master.measurement) in ("T", "A", "P", "L"):
                    ok = True
        if not ok:
            yield (
                (
                    "heat input is on flow control only: reset it from a temperature or composition "
                    "(cascade), or record why a fixed duty is right (basis TR-04)"
                ),
                e.tag,
                (e,),
            )


@rule("TR-05", "warning")
def heat_input_cutoff(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "heat-input" not in ix.traits[e.tag] or "combustion" in ix.traits[e.tag]:
            continue
        on_medium = {
            it.tag
            for _, ln in _medium_lines(ctx, e, ("steam", "condensate"))
            for it in ln.items
            if it.tag
        }
        if not any(set(il.effects) & on_medium for il in ctx.m.interlocks):
            yield (
                (
                    "no trip cuts the heat input on high pressure or temperature; consider one as a hold "
                    "for the safety review (basis TR-05 if relief alone is the safeguard)"
                ),
                e.tag,
                (e,),
            )


@rule("TR-06", "warning")
def coolant_return_temperature(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "heat-removal" not in ix.traits[e.tag]:
            continue
        for n, ln in _medium_lines(ctx, e, ("liquid",)):
            if ctx.endpoint(ln.from_)[:3] != ("equipment", e.tag, n.id):
                continue
            # A relief, vent or drain off the coolant side is not the coolant return.
            if n.service in ("relief", "vent", "drain") or any(
                it.kind in RELIEF_KINDS for it in ln.items
            ):
                continue
            if not any(it.kind == "thermowell" for it in ln.items) and not any(
                it.kind == "thermowell" for it in n.items
            ):
                yield (
                    f"coolant return {ctx.line_label(ln)} has no temperature indicator",
                    e.tag,
                    (e,),
                )


def _relief_on(ctx, e, nozzles):
    ids = {n.id for n in nozzles}
    for n in e.nozzles:
        if n.id in ids and any(it.kind in RELIEF_KINDS for it in n.items):
            return True
    for ln in ctx.lines:
        for ep in (ln.from_, ln.to):
            k, t, nz = ctx.endpoint(ep)
            if k == "equipment" and t == e.tag and nz in ids:
                if any(it.kind in RELIEF_KINDS for it in ln.items):
                    return True
                if any(
                    it.kind in RELIEF_KINDS for br in ctx.lines_from_tees(ln) for it in br.items
                ):
                    return True
    return False


def _second_side(ctx, e):
    return [n for n in e.nozzles if n.fluid and n.fluid != e.contents and n.fluid in ctx.fluids]


@rule("TR-07")
def tube_rupture(ctx: Context):
    ix = _ix(ctx)
    ratio = ctx.p.policy.get("tube_rupture_ratio", 1.3)
    for e in _process_equipment(ctx):
        if "two-fluids" not in ix.traits[e.tag]:
            continue
        side2 = _second_side(ctx, e)
        if not side2:
            continue
        if e.design_p_barg is None or e.design_p2_barg is None:
            yield (
                (
                    "state the design pressure of both sides (design_p_barg, design_p2_barg) so the tube "
                    "rupture case can be judged"
                ),
                e.tag,
                (e,),
            )
            continue
        p1, p2 = e.design_p_barg, e.design_p2_barg
        if max(p1, p2) <= ratio * min(p1, p2):
            continue
        if p2 < p1:
            if not _relief_on(ctx, e, side2):
                yield (
                    (
                        f"tube rupture: the {p1:g} barg side can overpressure the {p2:g} barg side; relieve the "
                        f"low-pressure side, or design it for the high side's pressure"
                    ),
                    e.tag,
                    (e,),
                )
        elif not (e.relief or "").strip() or (e.relief or "").startswith("none"):
            yield (
                (
                    f"tube rupture: the {p2:g} barg side can overpressure the {p1:g} barg side, which has no "
                    f"relief path"
                ),
                e.tag,
                (e,),
            )


@rule("TR-08")
def exchanger_thermal_relief(ctx: Context):
    ix = _ix(ctx)
    for e in _process_equipment(ctx):
        if "two-fluids" not in ix.traits[e.tag] and "heat-removal" not in ix.traits[e.tag]:
            continue
        side = _medium_lines(ctx, e, ("liquid",))
        if len(side) < 2:
            continue
        blocked = all(any(is_block(it) for it in ln.items) for _, ln in side)
        if blocked and not _relief_on(ctx, e, [n for n, _ in side]):
            yield (
                (
                    "the coolant side can be blocked in full of liquid while the process side heats it; "
                    "add thermal relief"
                ),
                e.tag,
                (e,),
            )


@rule("TR-09", "warning")
def seal_plan(ctx: Context):
    ix = _ix(ctx)
    for e in ctx.m.equipment:
        if e.kind != "pump-centrifugal" or "hazardous" not in ix.traits[e.tag]:
            continue
        if not e.seal_plan:
            yield "no seal plan stated for a pump in hazardous service (seal_plan)", e.tag, (e,)


@rule("TR-13")
def light_ends_drains(ctx: Context):
    def bad(it):
        return it.kind == "valve" and it.role in ("drain", "bleed") and not it.double

    for ln in ctx.lines:
        f = ctx.fluid(ln)
        if f is None or "light-ends" not in f.hazards:
            continue
        for i, it in enumerate(ln.items):
            if bad(it):
                yield (
                    (f"{it.role} in light-ends service needs two valves in series (double)"),
                    ctx.where(ln, it, i),
                    (it, ln),
                )
    for e in ctx.m.equipment:
        for n in e.nozzles:
            f = ctx.fluids.get(n.fluid or e.contents)
            if f is None or "light-ends" not in f.hazards:
                continue
            for it in n.items:
                if bad(it):
                    yield (
                        (
                            f"{it.role} valve on nozzle {n.id} in light-ends service needs two valves in series "
                            f"(double)"
                        ),
                        e.tag,
                        (it, e),
                    )


# =========================================================== families


@rule("SYS-07", "warning")
def unknown_traits_and_families(ctx: Context):
    for e in ctx.m.equipment:
        for t in e.traits:
            if t.lstrip("-") not in TRAITS:
                yield f"trait '{t}' is not one of {sorted(TRAITS)}", e.tag, (e,)
        if family_of(e) is None:
            yield (
                (
                    "no family rules for this kind of equipment: the system and trait rules still apply, "
                    "but check its process design by hand"
                ),
                e.tag,
                (e,),
            )


@rule("COL-02", "warning")
def tray_numbers(ctx: Context):
    for e in ctx.m.equipment:
        if e.kind != "column":
            continue
        for n in e.nozzles:
            if (
                n.side in ("left", "right")
                and (n.service or "process")
                not in ("instrument", "relief", "vent", "drain", "manway")
                and n.tray is None
                and not any(it.kind in ("tap", "thermowell") for it in n.items)
            ):
                yield f"nozzle {n.id} has no tray number (tray)", e.tag, (e,)


@rule("COL-03", "warning")
def column_dp(ctx: Context):
    ix = _ix(ctx)
    for e in ctx.m.equipment:
        if e.kind == "column" and not ix.instruments_on(e.tag, "PD"):
            yield (
                "no differential pressure measurement across the column (flooding and fouling)",
                e.tag,
                (e,),
            )


@rule("COL-04", "warning")
def column_temperatures(ctx: Context):
    ix = _ix(ctx)
    for e in ctx.m.equipment:
        if e.kind == "column" and len(ix.instruments_on(e.tag, "T")) < 3:
            yield (
                (
                    "fewer than three temperature measurements: show at least the top, the bottom and the "
                    "control tray"
                ),
                e.tag,
                (e,),
            )


@rule("TR-21")
def air_fuel_cross_limited(ctx: Context):
    """Fired equipment: fuel and air flow loops, each fed through a cross-limiting selector, and any analyzer
    (O2) trim acting on the ratio rather than setting the air flow on its own."""
    ix = _ix(ctx)
    for e in ctx.m.equipment:
        if "combustion" not in ix.traits[e.tag]:
            continue
        fuel, air = set(), set()
        for ln in ctx.lines:
            kind, tag, _ = ctx.endpoint(ln.to)
            if kind != "equipment" or tag != e.tag:
                continue
            fl = ctx.fluid(ln)
            if fl is None or (fl.phase != "gas" and "flammable" not in (fl.hazards or [])):
                continue
            valves = {
                it.tag
                for it in ln.items
                if getattr(it, "kind", None) == "control_valve" and it.tag and not it.sis
            }
            (fuel if "flammable" in (fl.hazards or []) else air).update(valves)
            if "flammable" not in (fl.hazards or []):
                # a fan whose discharge feeds this line is an air final element too (a speed drive)
                k2, fan, _ = ctx.endpoint(ln.from_)
                if (
                    k2 == "equipment"
                    and fan in ctx.equipment
                    and ctx.equipment[fan].kind in ("blower", "compressor")
                ):
                    air.add(fan)
        if not fuel or not air:
            yield (
                (
                    "no fuel and air flow control found: fired equipment needs a fuel flow loop and an air flow "
                    "loop, cross-limited so the burner cannot run fuel-rich. Add them, or record that the burner "
                    "vendor's package holds them (basis TR-21)"
                ),
                e.tag,
                (e,),
            )
            continue
        for what, finals in (("fuel", fuel), ("air", air)):
            loops = [lp for lp in ctx.m.loops if set(lp.final) & finals]
            if not loops:
                yield f"no {what} flow loop drives {', '.join(sorted(finals))}", e.tag, (e,)
                continue
            for lp in loops:
                feeders = [o for o in ctx.m.loops if lp.controller in o.final]
                if not any(o.kind == "selector" for o in feeders):
                    yield (
                        (
                            f"{what} flow controller {lp.controller} takes its setpoint without a cross-limiting "
                            f"selector: {'fuel must be limited by the measured air flow' if what == 'fuel' else 'air must be held up by the measured fuel flow'} "
                            f"(lead-lag), or the burner runs fuel-rich while the loops move"
                        ),
                        e.tag,
                        (e, lp),
                    )
                if what == "air":
                    for o in feeders:
                        if _variable(o.measurement) == "A" or _letters(o.controller).startswith(
                            "A"
                        ):
                            yield (
                                (
                                    f"analyzer controller {o.controller} sets air flow controller {lp.controller} "
                                    f"directly: an O2 trim adjusts the air/fuel ratio within a clamped band, it "
                                    f"does not set the air flow on its own"
                                ),
                                e.tag,
                                (e, lp),
                            )
