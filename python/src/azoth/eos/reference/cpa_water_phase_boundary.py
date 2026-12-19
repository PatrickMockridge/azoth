"""``eos.cpa_water_phase_boundary`` - the three water-phase boundaries of a Statoil-CPA fluid.

The mirror of ``crates/azoth-eos/src/cpa_water_phase_boundary.rs``. NeqSim's
``CpaWaterPhaseBoundaryCalculator``: on a ``SystemSrkCPAstatoil`` with mixing rule 10, one
liquid-water gas dew point (the mixed-liquid route), one ice point (the tabulated solid's
water branch) and one hydrate formation temperature (Guo-Finch, the model NeqSim selects for
a ``SystemSrkCPA``). Each boundary is independent: one failure cannot remove another.
"""

from __future__ import annotations

import dataclasses
import math
from dataclasses import dataclass
from typing import Literal

from azoth import _models_gen
from azoth.core.errors import (
    AzothError,
    InvalidInputError,
    OutOfRangeError,
    SolverNotConvergedError,
)
from azoth.core.numerics import divide
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import (
    CpaWaterBoundaryRow,
    CpaWaterPhaseBoundaryResult,
    Phase,
    TpMultiflashResult,
)
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.mixture import Mixture
from azoth.eos.reference import _hydrate
from azoth.eos.reference._association import RDF_CHAPMAN
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.freezing_point import _log, _solve
from azoth.eos.reference.hydrate_inhibitor_wt import AQUEOUS, GAS, OIL, phase_label
from azoth.eos.reference.tp_multiflash import tp_multiflash
from azoth.eos.reference.tp_solid_flash import (
    METHANE_NEVER_FREEZES,
    _tabulated_solid_fugacity,
)

MODEL_ID = "eos.cpa_water_phase_boundary"

#: ``SystemSrkCPAstatoil``'s ``modelName``.
MODEL = "CPAs-SRK-EOS-statoil"

#: The CPA mixing rule the class requires.
MIXING_RULE = 10.0

#: The calculator's dew acceptance.
DEW_TOLERANCE = 1.0e-7

#: The calculator's ice acceptance.
ICE_TOLERANCE = 1.0e-8

#: The calculator's hydrate acceptance.
HYDRATE_TOLERANCE = 1.0e-6

#: The class's fixed explanation, ``WaterPhaseBoundaryResult.getExplanation``.
EXPLANATION = (
    "Separate equilibrium calculations on the same initial inventory: liquid water is "
    "metastable below freezing; ice is a pure solid-water reference; hydrate is a "
    "water/guest clathrate. Ice and hydrate use the actual coexisting fluid split, "
    "including oil and inhibitors. These are not a sequential cooling path: precipitation "
    "changes the remaining water inventory. Equilibrium convergence does not establish "
    "nucleation kinetics or experimental accuracy."
)

DEW_REFERENCE = "incipient water-rich liquid"
DEW_GAS_REFERENCE = "liquid-water gas dew point"
ICE_REFERENCE = "pure water ice"
HYDRATE_REFERENCE = "water/guest hydrate"

DEW_DIAGNOSTIC = (
    "Fixed-feed gas against an incipient water-rich liquid (>50 mol% water), including "
    "dissolved components. Metastable liquid below freezing; other liquid branches are not "
    "globally stability-tested."
)
DEW_NOT_APPLICABLE = (
    "A gas dew point is not defined from the overall composition of an already "
    "liquid/multiphase fluid. Use a defined gas-phase sample or a dedicated multiphase "
    "water-phase boundary calculation."
)
ICE_DIAGNOSTIC = (
    "Ice equilibrium against the complete coexisting fluid, retaining inhibitors and oil. "
    "The fusion/heat-capacity reference is an approximation, not the full IAPWS ice EOS."
)
HYDRATE_DIAGNOSTIC = (
    "Hydrate-water equilibrium uses the actual aqueous water fugacity, or gas water "
    "fugacity when no aqueous phase exists. Oil, dissolved guests and inhibitors remain in "
    "the fluid calculation; no free water is added."
)
HYDRATE_NOT_APPLICABLE = (
    "No positive hydrate-former inventory is present; a guest-free water reference is not a "
    "gas-hydrate onset."
)
CONVERGED_FAILURE = "Boundary did not meet finite-temperature and residual criteria"

#: The mixed-liquid dew route's stop, ``WaterDewPointTemperatureFlash.FUGACITY_TOLERANCE``.
MIXED_LIQUID_TOLERANCE = 1.0e-9

#: The dissolved-composition loop's stop and cap.
MIXED_LIQUID_DISSOLVED_TOLERANCE = 1.0e-9
MIXED_LIQUID_DISSOLVED_STEPS = 100

#: The hydrate secant's cap and tolerance, the class's own.
CLASS_MAXIMUM_ITERATIONS = 50
CLASS_TOLERANCE = 1.0e-6


@dataclass(frozen=True)
class _View:
    """One phase's label, composition and log fugacity coefficients."""

    label: str
    composition: list[float]
    ln_phi: list[float]


@dataclass
class _Dew:
    """The mixed-liquid dew point's answer."""

    temperature: float
    residual: float
    liquid_composition: list[float]


def _phase_name(label: str) -> str:
    return {GAS: "GAS", OIL: "OIL", AQUEOUS: "AQUEOUS"}[label]


def _phase_rank(label: str) -> int:
    return {GAS: 0, OIL: 1, AQUEOUS: 2}[label]


def _state_view(
    mixture: Mixture, t: float, p: float, composition: list[float], liquid: bool
) -> _View:
    reduced = reduced_parameters(mixture, t, p)
    state = phase_state(reduced, mixture.effective_kij(t), composition, liquid=liquid)
    label = phase_label(mixture, reduced, composition, state.z)
    return _View(label=label, composition=list(composition), ln_phi=list(state.ln_phi))


def _views_from_flash(
    mixture: Mixture, t: float, p: float, flash: TpMultiflashResult
) -> list[_View]:
    reduced = reduced_parameters(mixture, t, p)
    views = [
        _View(
            label=phase_label(mixture, reduced, list(composition), z_factor),
            composition=list(composition),
            ln_phi=list(coefficients),
        )
        for composition, z_factor, coefficients in zip(
            flash.x, flash.z_factor, flash.ln_phi, strict=True
        )
    ]
    views.sort(key=lambda view: _phase_rank(view.label))
    return views


def _views_at(mixture: Mixture, t: float, p: float, z: list[float]) -> list[_View]:
    flash = tp_multiflash(mixture, from_si(t, "K"), from_si(p, "Pa"), z)
    return _views_from_flash(mixture, t, p, flash)


def _mixed_liquid_states(
    mixture: Mixture, z: list[float], liquid: list[float], t: float, p: float
) -> tuple[list[float], list[float]]:
    reduced = reduced_parameters(mixture, t, p)
    kij = mixture.effective_kij(t)
    gas = phase_state(reduced, kij, z, liquid=False)
    aqueous = phase_state(reduced, kij, liquid, liquid=True)
    return list(gas.ln_phi), list(aqueous.ln_phi)


def _mixed_liquid_residual(
    mixture: Mixture, z: list[float], liquid: list[float], water: int, t: float, p: float
) -> float:
    for _ in range(MIXED_LIQUID_DISSOLVED_STEPS):
        gas, coefficients = _mixed_liquid_states(mixture, z, liquid, t, p)
        following = [0.0] * len(z)
        total = 0.0
        for index in range(len(z)):
            if index == water:
                continue
            following[index] = (
                0.0
                if z[index] == 0.0
                else math.exp(math.log(z[index]) + gas[index] - coefficients[index])
            )
            total += following[index]
        if not math.isfinite(total) or total >= 0.5:
            raise InvalidInputError(
                "z",
                "No water-rich incipient liquid; use the full multiphase operation",
            )
        following[water] = 1.0 - total
        difference = 0.0
        for index in range(len(z)):
            difference = max(
                difference, abs(following[index] - liquid[index]) / (1.0e-12 + following[index])
            )
            liquid[index] = following[index]
        if difference <= MIXED_LIQUID_DISSOLVED_TOLERANCE:
            gas, coefficients = _mixed_liquid_states(mixture, z, liquid, t, p)
            value = (
                math.log(z[water]) + gas[water] - math.log(following[water]) - coefficients[water]
            )
            if not math.isfinite(value):
                raise OutOfRangeError(
                    "P", p, "Non-finite water fugacity in the mixed-liquid dew point"
                )
            return value
    raise SolverNotConvergedError(
        iterations=MIXED_LIQUID_DISSOLVED_STEPS,
        residual=math.nan,
        tolerance=MIXED_LIQUID_DISSOLVED_TOLERANCE,
    )


def _mixed_liquid_dew(mixture: Mixture, z: list[float], water: int, p: float) -> _Dew:
    dry = 1.0 - z[water]
    liquid = [
        (0.9999 if dry > 0.0 else 1.0)
        if index == water
        else (1.0e-4 * z[index] / dry if dry > 0.0 else 0.0)
        for index in range(len(z))
    ]
    component = mixture.components[water]
    maximum = 0.95 * float(component.Tc.to("K").magnitude)
    start = max(100.0, min(maximum, component.melting_point_temperature))

    def residual(t: float) -> float:
        return _mixed_liquid_residual(mixture, z, liquid, water, t, p)

    lower = start
    upper = start
    lower_residual = residual(lower)
    upper_residual = lower_residual
    while lower_residual < 0.0 and lower > 100.0:
        lower = max(100.0, lower - 10.0)
        lower_residual = residual(lower)
    while upper_residual > 0.0 and upper < maximum:
        upper = min(maximum, upper + 10.0)
        upper_residual = residual(upper)
    if lower_residual < 0.0 or upper_residual > 0.0:
        raise SolverNotConvergedError(
            iterations=0, residual=lower_residual, tolerance=MIXED_LIQUID_TOLERANCE
        )

    for iteration in range(100):
        temperature = lower - lower_residual * (upper - lower) / (upper_residual - lower_residual)
        if (
            iteration % 2 == 1
            or not math.isfinite(temperature)
            or temperature <= lower
            or temperature >= upper
        ):
            temperature = 0.5 * (lower + upper)
        value = residual(temperature)
        if abs(value) <= MIXED_LIQUID_TOLERANCE:
            return _Dew(
                temperature=temperature,
                residual=value,
                liquid_composition=list(liquid),
            )
        if value > 0.0:
            lower = temperature
            lower_residual = value
        else:
            upper = temperature
            upper_residual = value

    raise SolverNotConvergedError(
        iterations=100,
        residual=max(lower_residual, abs(upper_residual)),
        tolerance=MIXED_LIQUID_TOLERANCE,
    )


def _inventory_phases(
    mixture: Mixture,
    index: int,
    z: list[float],
    t: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> list[tuple[float, float]]:
    from azoth.eos.reference.pt_flash import pt_flash

    if inventory == "two_phase":
        flash = pt_flash(mixture, from_si(t, "K"), from_si(p, "Pa"), z)
        if flash.phase is Phase.TWO_PHASE:
            beta = flash.vapour_fraction if flash.vapour_fraction is not None else 0.0
            return [
                (1.0 - beta, flash.ln_phi_liquid[index]),
                (beta, flash.ln_phi_vapour[index]),
            ]
        if flash.phase is Phase.ALL_LIQUID:
            return [(1.0, flash.ln_phi_liquid[index])]
        return [(1.0, flash.ln_phi_vapour[index])]

    multi = tp_multiflash(mixture, from_si(t, "K"), from_si(p, "Pa"), z)
    phases = [
        (fraction, coefficients[index])
        for fraction, coefficients in zip(multi.phase_fractions, multi.ln_phi, strict=True)
        if fraction > 0.0 and len(coefficients) > index
    ]
    if not phases:
        raise OutOfRangeError(
            "P",
            p,
            "the multiphase flash left no phase that carries the solid's component",
        )
    return phases


def _freezing_residual(
    mixture: Mixture,
    z: list[float],
    index: int,
    solid: str,
    t: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> float:
    if not math.isfinite(z[index]) or z[index] <= 0.0:
        raise InvalidInputError(
            "solid",
            f"`{solid}` has no overall mole fraction, and a solid cannot appear from a "
            f"substance the feed does not have",
        )
    phi_solid = (
        METHANE_NEVER_FREEZES
        if solid.strip().lower() == "methane"
        else _tabulated_solid_fugacity(
            mixture, index, solid, t, p, from_si(t, "K"), from_si(p, "Pa"), "srk"
        )
    )
    ln_phi_solid = _log(phi_solid)
    terms = [
        _log(amount) + ln_phi_solid - ln_phi
        for amount, ln_phi in _inventory_phases(mixture, index, z, t, p, inventory)
        if amount > 0.0
    ]
    maximum = max(terms)
    if not math.isfinite(maximum):
        raise OutOfRangeError(
            "P",
            p,
            "no phase of the flashed fluid has a finite fugacity contribution at this state",
        )
    scaled = sum(math.exp(term - maximum) for term in terms)
    return _log(z[index]) - maximum - _log(scaled)


def _freezing(
    mixture: Mixture,
    z: list[float],
    index: int,
    p: float,
    start: float,
    inventory: Literal["two_phase", "multiflash"],
) -> tuple[float, float, int]:
    temperature, iterations, value = _solve(
        lambda t: _freezing_residual(mixture, z, index, "water", t, p, inventory),
        start,
        {"tolerance": 1.0e-10},
    )
    return temperature, value, iterations


def _inventory_fugacities(
    mixture: Mixture,
    z: list[float],
    water_index: int,
    t: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> tuple[list[float], float]:
    from azoth.eos.reference.pt_flash import pt_flash

    if inventory == "two_phase":
        flash = pt_flash(mixture, from_si(t, "K"), from_si(p, "Pa"), z)
        two_phase = flash.phase is Phase.TWO_PHASE
        composition = list(flash.y) if two_phase else list(z)
        coefficients = (
            flash.ln_phi_liquid if flash.phase is Phase.ALL_LIQUID else flash.ln_phi_vapour
        )
        guests = [
            fraction * math.exp(coefficient) * p
            for fraction, coefficient in zip(composition, coefficients, strict=True)
        ]
        return guests, guests[water_index]

    multi = tp_multiflash(mixture, from_si(t, "K"), from_si(p, "Pa"), z)
    if not multi.x:
        raise OutOfRangeError("P", p, "the multiphase flash returned no phase")
    reduced = reduced_parameters(mixture, t, p)
    labels = [
        phase_label(mixture, reduced, list(composition), z_factor)
        for composition, z_factor in zip(multi.x, multi.z_factor, strict=True)
    ]
    if GAS not in labels:
        raise OutOfRangeError(
            "P",
            p,
            "the hydrate fluid has no gas phase, which setFug reads its guests from",
        )
    gas = labels.index(GAS)
    water_phase = gas
    largest = 0.3
    for index, row in enumerate(multi.x):
        fraction = row[water_index] if water_index < len(row) else 0.0
        if fraction > largest:
            largest = fraction
            water_phase = index
    guests = [
        fraction * math.exp(coefficient) * p
        for fraction, coefficient in zip(multi.x[gas], multi.ln_phi[gas], strict=True)
    ]
    water = multi.x[water_phase][water_index] * math.exp(multi.ln_phi[water_phase][water_index]) * p
    return guests, water


def _hydrate_diff(
    mixture: Mixture,
    hydration: _hydrate.Hydration,
    z: list[float],
    water_index: int,
    t: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> float:
    guests, water = _inventory_fugacities(mixture, z, water_index, t, p, inventory)
    _structure, coefficient = _hydrate.stable_structure(
        hydration.guests, guests, _hydrate.GUO_FINCH, t, p, 0.0
    )
    return 1.0 - divide(coefficient * p, water)


def _hydrate_class(
    mixture: Mixture,
    hydration: _hydrate.Hydration,
    z: list[float],
    start: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> tuple[float, float, int, int]:
    water_index = hydration.water_index
    if water_index is None:
        raise InvalidInputError(
            "components", "the hydrate fluid has no water, and a hydrate is water's"
        )
    temperature = min(350.0, max(150.0, start))
    diff = _hydrate_diff(mixture, hydration, z, water_index, temperature, p, inventory)
    old_temperature = temperature
    old_old_temperature = temperature
    old_diff = 0.0
    old_old_diff = 0.0
    lower = math.nan
    lower_residual = math.nan
    upper = math.nan
    upper_residual = math.nan
    iterations = 0

    while True:
        iterations += 1
        if diff > 0.0:
            lower, lower_residual = temperature, diff
        elif diff < 0.0:
            upper, upper_residual = temperature, diff
        old_old_temperature, old_temperature = old_temperature, temperature
        old_old_diff, old_diff = old_diff, diff

        if iterations < 3:
            step = max(-10.0, min(10.0, -diff * 5.0))
        else:
            derivative = (old_diff - old_old_diff) / (old_temperature - old_old_temperature)
            if math.isfinite(derivative) and abs(derivative) > 1.0e-10:
                step = max(-10.0, min(10.0, divide(old_diff, derivative)))
            else:
                step = max(-5.0, min(5.0, -diff * 3.0))
        if not math.isfinite(step):
            step = -5.0 if diff > 0.0 else 5.0
        temperature -= step

        if math.isfinite(lower) and math.isfinite(upper) and lower < upper:
            width = upper - lower
            interpolated = lower + width * lower_residual / (lower_residual - upper_residual)
            margin = 0.1 * width
            temperature = (
                lower + 0.5 * width
                if iterations % 4 == 0
                or not math.isfinite(interpolated)
                or interpolated <= lower + margin
                or interpolated >= upper - margin
                else interpolated
            )
        temperature = min(350.0, max(150.0, temperature))
        diff = _hydrate_diff(mixture, hydration, z, water_index, temperature, p, inventory)

        if iterations > 3 and abs(diff) > abs(old_diff) * 1.1:
            temperature = 0.5 * (old_temperature + temperature)
            diff = _hydrate_diff(mixture, hydration, z, water_index, temperature, p, inventory)
        if math.isfinite(diff) and abs(diff) <= CLASS_TOLERANCE:
            break
        if iterations >= CLASS_MAXIMUM_ITERATIONS:
            raise SolverNotConvergedError(
                iterations=iterations, residual=diff, tolerance=CLASS_TOLERANCE
            )

    guests, _water = _inventory_fugacities(mixture, z, water_index, temperature, p, inventory)
    structure, _coefficient = _hydrate.stable_structure(
        hydration.guests, guests, _hydrate.GUO_FINCH, temperature, p, 0.0
    )
    return temperature, diff, iterations, structure


def _activity_phase(views: list[_View]) -> _View | None:
    for view in views:
        if view.label == AQUEOUS:
            return view
    for view in reversed(views):
        if view.label == GAS:
            return view
    return None


def _water_activity(view: _View, water: int, t: float, p: float) -> float | None:
    if len(view.composition) <= water or len(view.ln_phi) <= water:
        return None
    phase = view.composition[water] * math.exp(view.ln_phi[water]) * p
    reference, _ = databank.mixture_of(["water"], eos="srk", associating=True)
    reference = dataclasses.replace(reference, rdf_form=RDF_CHAPMAN, cpa_alpha="statoil")
    reduced = reduced_parameters(reference, t, p)
    state = phase_state(reduced, reference.effective_kij(t), [1.0], liquid=True)
    pure = math.exp(state.ln_phi[0]) * p
    activity = divide(phase, pure)
    return activity if math.isfinite(activity) and activity > 0.0 else None


def _phase_reference(condensed: str, views: list[_View]) -> str:
    """``<condensed reference> against <phase types>``.

    The class prints each phase's water and inhibitor mole fractions; this port prints the
    phase types only, because the fractions are the flash's and the two implementations'
    flashes differ below the case tolerance.
    """
    phases = "; ".join(_phase_name(view.label) for view in views)
    return f"{condensed} against {phases}"


def _converged(
    boundary: str,
    temperature: float,
    residual: float,
    activity: float | None,
    diagnostic: str,
    phase_reference: str,
) -> CpaWaterBoundaryRow:
    return CpaWaterBoundaryRow(
        boundary=boundary,
        status="converged",
        temperature=from_si(temperature, "K"),
        residual=residual,
        water_activity=activity,
        diagnostic=diagnostic,
        phase_reference=phase_reference,
    )


def _failed(boundary: str, diagnostic: str, phase_reference: str) -> CpaWaterBoundaryRow:
    return CpaWaterBoundaryRow(
        boundary=boundary,
        status="failed",
        temperature=None,
        residual=None,
        water_activity=None,
        diagnostic=diagnostic,
        phase_reference=phase_reference,
    )


def _not_applicable(boundary: str, diagnostic: str, phase_reference: str) -> CpaWaterBoundaryRow:
    return CpaWaterBoundaryRow(
        boundary=boundary,
        status="not_applicable",
        temperature=None,
        residual=None,
        water_activity=None,
        diagnostic=diagnostic,
        phase_reference=phase_reference,
    )


def _dew_boundary(mixture: Mixture, z: list[float], water: int, p: float) -> CpaWaterBoundaryRow:
    try:
        dew = _mixed_liquid_dew(mixture, z, water, p)
        gas = _state_view(mixture, dew.temperature, p, z, liquid=False)
        liquid = _state_view(mixture, dew.temperature, p, dew.liquid_composition, liquid=True)
    except AzothError as error:
        return _failed("liquid_water", str(error), DEW_REFERENCE)
    views = [gas, liquid]
    if not math.isfinite(dew.residual) or abs(dew.residual) > DEW_TOLERANCE:
        return _failed("liquid_water", CONVERGED_FAILURE, DEW_REFERENCE)
    activity_view = _activity_phase(views)
    try:
        activity = (
            _water_activity(activity_view, water, dew.temperature, p)
            if activity_view is not None
            else None
        )
    except AzothError as error:
        return _failed("liquid_water", str(error), DEW_REFERENCE)
    return _converged(
        "liquid_water",
        dew.temperature,
        dew.residual,
        activity,
        DEW_DIAGNOSTIC,
        _phase_reference(DEW_REFERENCE, views),
    )


def _ice_boundary(
    mixture: Mixture,
    z: list[float],
    water: int,
    start: float,
    p: float,
    inventory: Literal["two_phase", "multiflash"],
) -> CpaWaterBoundaryRow:
    try:
        temperature, residual, _iterations = _freezing(mixture, z, water, p, start, inventory)
        if (
            not math.isfinite(residual) or abs(residual) > ICE_TOLERANCE
        ) and inventory == "two_phase":
            temperature, residual, _iterations = _freezing(
                mixture, z, water, p, start, "multiflash"
            )
    except AzothError as error:
        if inventory == "two_phase":
            try:
                temperature, residual, _iterations = _freezing(
                    mixture, z, water, p, start, "multiflash"
                )
            except AzothError as fallback:
                return _failed("ice", str(fallback), ICE_REFERENCE)
        else:
            return _failed("ice", str(error), ICE_REFERENCE)
    if not math.isfinite(residual) or abs(residual) > ICE_TOLERANCE:
        return _failed("ice", CONVERGED_FAILURE, ICE_REFERENCE)
    try:
        views = _views_at(mixture, temperature, p, z)
        activity_view = _activity_phase(views)
        activity = (
            _water_activity(activity_view, water, temperature, p)
            if activity_view is not None
            else None
        )
    except AzothError as error:
        return _failed("ice", str(error), ICE_REFERENCE)
    return _converged(
        "ice",
        temperature,
        residual,
        activity,
        ICE_DIAGNOSTIC,
        _phase_reference(ICE_REFERENCE, views),
    )


def _hydrate_boundary(
    mixture: Mixture,
    names: list[str],
    z: list[float],
    water: int,
    start: float,
    p: float,
) -> CpaWaterBoundaryRow:
    try:
        hydration = _hydrate.hydration_for(names)
        temperature, residual, _iterations, _structure = _hydrate_class(
            mixture, hydration, z, start, p, "multiflash"
        )
    except AzothError as error:
        return _failed("hydrate", str(error), HYDRATE_REFERENCE)
    if not math.isfinite(residual) or abs(residual) > HYDRATE_TOLERANCE:
        return _failed("hydrate", CONVERGED_FAILURE, HYDRATE_REFERENCE)
    try:
        views = _views_at(mixture, temperature, p, z)
        activity_view = _activity_phase(views)
        activity = (
            _water_activity(activity_view, water, temperature, p)
            if activity_view is not None
            else None
        )
    except AzothError as error:
        return _failed("hydrate", str(error), HYDRATE_REFERENCE)
    return _converged(
        "hydrate",
        temperature,
        residual,
        activity,
        HYDRATE_DIAGNOSTIC,
        _phase_reference(HYDRATE_REFERENCE, views),
    )


def cpa_water_phase_boundary(
    components: list[str], z: list[float], T: Q, P: Q
) -> CpaWaterPhaseBoundaryResult:
    """The three water-phase boundaries of a Statoil-CPA fluid.

    Raises:
        InvalidInputError: if ``z`` does not match ``components``, a mole fraction is
            negative or the set does not sum to one, water is absent or carries no
            inventory, or the fluid cannot be built.
        OutOfRangeError: if ``T`` or ``P`` is not positive.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if len(components) != len(z):
        raise InvalidInputError(
            "z",
            f"{len(components)} component(s) and {len(z)} mole fraction(s)",
        )
    if any(not math.isfinite(value) or value < 0.0 for value in z):
        first = next(value for value in z if not math.isfinite(value) or value < 0.0)
        raise InvalidInputError(
            "z",
            f"a mole fraction is {first} but a mole fraction cannot be negative or non-finite",
        )
    total = sum(z)
    if abs(total - 1.0) > 1.0e-09:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            f"make a composition error invisible in every number downstream, so it is "
            f"refused instead",
        )
    names = [name.strip().lower() for name in components]
    if "water" not in names:
        raise InvalidInputError(
            "components", "CPA water boundaries require positive finite water content"
        )
    water = names.index("water")
    if z[water] <= 0.0:
        raise InvalidInputError(
            "components", "CPA water boundaries require positive finite water content"
        )

    mixture, _ = databank.mixture_of(names, eos="srk", associating=True)
    mixture = dataclasses.replace(mixture, rdf_form=RDF_CHAPMAN, cpa_alpha="statoil")
    has_former = any(
        z[index] > 0.0 and databank.entry(names[index]).hydrate_former
        for index in range(len(names))
    )

    try:
        initial: list[_View] | None = _views_at(mixture, t_si, p_si, z)
    except AzothError:
        initial = None

    if initial is not None and len(initial) == 1 and initial[0].label == GAS:
        liquid_water = _dew_boundary(mixture, z, water, p_si)
        boundary_inventory: Literal["two_phase", "multiflash"] = "two_phase"
    elif initial is not None:
        liquid_water = _not_applicable(
            "liquid_water",
            DEW_NOT_APPLICABLE,
            _phase_reference(DEW_GAS_REFERENCE, initial),
        )
        boundary_inventory = "multiflash"
    else:
        liquid_water = _failed("liquid_water", "the input state's flash failed", DEW_REFERENCE)
        boundary_inventory = "multiflash"

    ice = _ice_boundary(mixture, z, water, t_si, p_si, boundary_inventory)
    hydrate = (
        _hydrate_boundary(mixture, names, z, water, t_si, p_si)
        if has_former
        else _not_applicable("hydrate", HYDRATE_NOT_APPLICABLE, HYDRATE_REFERENCE)
    )

    boundaries = (liquid_water, ice, hydrate)
    complete = all(row.status == "converged" for row in boundaries)
    return CpaWaterPhaseBoundaryResult(
        pressure=from_si(p_si, "Pa"),
        model=MODEL,
        mixing_rule=MIXING_RULE,
        water_mole_fraction=z[water],
        mole_fractions=tuple(z),
        boundaries=boundaries,
        complete=complete,
        explanation=EXPLANATION,
        warnings=tuple(warnings),
    )


__all__ = ["cpa_water_phase_boundary"]
