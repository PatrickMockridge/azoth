"""``reactions.amine_electrolyte_bubble_pressure`` - coupled incipient-vapour pressure.

Spec: ``specs/models/reactions/amine_electrolyte_bubble_pressure.toml``. Python twin of
``crates/azoth-reactions/src/amine_electrolyte_bubble_pressure.rs``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass

from azoth import _models_gen
from azoth.core.errors import (
    InvalidInputError,
    PropertyUnavailableError,
    SolverNotConvergedError,
)
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineElectrolyteBubblePressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.reactions.reference import _amine_electrolyte_coupled as _coupled
from azoth.reactions.reference.amine_electrolyte_speciation import (
    _Context,
    _Diagnostics,
)
from azoth.reactions.reference.amine_electrolyte_tp_flash import (
    validate_chemistry,
    validate_moles,
)

MODEL_ID = "reactions.amine_electrolyte_bubble_pressure"
INCIPIENT_VAPOUR_ITERATIONS = 100
INCIPIENT_VAPOUR_TOLERANCE = 1.0e-12
BUBBLE_PRESSURE_ITERATIONS = 60
BUBBLE_RESIDUAL_TOLERANCE = 1.0e-9
BUBBLE_BRACKET_RELATIVE_TOLERANCE = 1.0e-9
PRESSURE_SCAN_FACTOR = 10.0
PRESSURE_LOW_LIMIT = 1.0e-2
PRESSURE_HIGH_LIMIT = 1.0e9


def _spec() -> dict[str, object]:
    return _models_gen.model(MODEL_ID)


def _si(spec: dict[str, object], name: str, value: float | Q) -> float:
    if isinstance(value, int | float):
        return float(value)
    return input_to_si(spec, name, value)


@dataclass(frozen=True, slots=True)
class BubbleEvaluation:
    pressure: float
    residual: float
    x_vapour: list[float]
    x_liquid: list[float]
    liquid_amounts: list[float]
    liquid_ln_phi: list[float]
    diagnostics: _Diagnostics
    context: _Context


def incipient_vapour(
    context: _Context,
    x_liquid: Sequence[float],
    liquid_ln_phi: Sequence[float],
) -> tuple[list[float], float, int]:
    n = len(x_liquid)
    ions = _coupled.ion_mask(context)
    water = _coupled.component_index(context, "water")
    co2 = _coupled.component_index(context, "CO2")
    y = [0.0] * n
    y[co2] = 0.9999
    y[water] = 0.0001
    change = 0.0
    total = 0.0
    for step in range(1, INCIPIENT_VAPOUR_ITERATIONS + 1):
        vapour = context.phase_state(y, liquid=False)
        raw = [0.0] * n
        total = 0.0
        for index in range(n):
            if ions[index]:
                raw[index] = 0.0
                continue
            value = x_liquid[index] * math.exp(liquid_ln_phi[index] - vapour.ln_phi[index])
            if not math.isfinite(value) or value < 0.0:
                raise PropertyUnavailableError(
                    "amine electrolyte",
                    "an incipient vapour trial",
                    f"the trial weight {value} at component {index} is not physical",
                )
            raw[index] = value
            total += value
        if not (total > 0.0) or not math.isfinite(total):
            raise PropertyUnavailableError(
                "amine electrolyte",
                "an incipient vapour trial",
                f"the trial weight sum {total} is not positive",
            )
        change = 0.0
        for index in range(n):
            updated = raw[index] / total
            change = max(change, abs(updated - y[index]))
            y[index] = updated
        if change < INCIPIENT_VAPOUR_TOLERANCE:
            return y, total, step
    raise SolverNotConvergedError(INCIPIENT_VAPOUR_ITERATIONS, change, INCIPIENT_VAPOUR_TOLERANCE)


def evaluate_pressure(
    components: Sequence[str],
    feed: Sequence[float],
    temperature: float,
    pressure_pa: float,
    start_species: Sequence[float] | None,
) -> BubbleEvaluation:
    context = _Context(components, temperature, pressure_pa)
    start = start_species if start_species is not None else feed
    amounts, diagnostics, _iterations, _warnings = context.solve_certified_from(feed, start)
    if (
        diagnostics.max_reaction_log_residual > _coupled.REACTION_LOG_RESIDUAL_TOLERANCE
        or abs(diagnostics.net_charge_moles) > _coupled.CHARGE_TOLERANCE_MOLES
    ):
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a certified equilibrium liquid",
            f"reaction residual {diagnostics.max_reaction_log_residual}, "
            f"charge {diagnostics.net_charge_moles} mol",
        )
    x_liquid = _coupled.normalise_amounts(amounts)
    liquid_state = context.phase_state(x_liquid, liquid=True)
    liquid_ln_phi = list(liquid_state.ln_phi)
    x_vapour, total, _vapour_iterations = incipient_vapour(context, x_liquid, liquid_ln_phi)
    return BubbleEvaluation(
        pressure=pressure_pa,
        residual=total - 1.0,
        x_vapour=x_vapour,
        x_liquid=x_liquid,
        liquid_amounts=amounts,
        liquid_ln_phi=liquid_ln_phi,
        diagnostics=diagnostics,
        context=context,
    )


def _finish(
    evaluation: BubbleEvaluation,
    feed: Sequence[float],
    iterations: int,
    input_warnings: Sequence[Warning],
) -> AmineElectrolyteBubblePressureResult:
    _coupled.screen_second_liquid(
        evaluation.context,
        evaluation.x_liquid,
        evaluation.liquid_ln_phi,
        evaluation.x_vapour,
    )
    element = _coupled.element_residual(evaluation.context, evaluation.liquid_amounts, feed)
    charge = _coupled.charge_moles(evaluation.context, evaluation.liquid_amounts)
    if (
        element > _coupled.ELEMENT_BALANCE_TOLERANCE_MOLES
        or abs(charge) > _coupled.CHARGE_TOLERANCE_MOLES
    ):
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a bubble-point liquid",
            f"element residual {element} mol, charge {charge} mol",
        )
    warnings: list[Warning] = list(input_warnings)
    warnings.extend(evaluation.context.preflight_warnings)
    return AmineElectrolyteBubblePressureResult(
        bubble_pressure=from_si(evaluation.pressure, "Pa"),
        incipient_vapour_composition=tuple(evaluation.x_vapour),
        equilibrated_liquid_composition=tuple(evaluation.x_liquid),
        saturation_residual=evaluation.residual,
        max_reaction_log_residual=(evaluation.diagnostics.max_reaction_log_residual),
        max_element_residual=from_si(element, "mol"),
        max_charge_moles=from_si(abs(charge), "mol"),
        iterations=iterations,
        warnings=tuple(warnings),
    )


def amine_electrolyte_bubble_pressure(
    chemistry: str,
    components: Sequence[str],
    moles: Sequence[Q],
    T: Q,
) -> AmineElectrolyteBubblePressureResult:
    """The bracketed incipient-vapour pressure of the MDEA/CO2/water liquid.

    Args:
        chemistry: the closed electrolyte chemistry; only ``mdea_co2_water`` is carried.
        components: the eight species in any order.
        moles: the analytical liquid component amounts, every entry positive and finite.
        T: absolute temperature.

    Returns:
        The bubble pressure, incipient vapour composition, equilibrated liquid
        composition, saturation residual, residuals and iterations.

    Raises:
        InvalidInputError: for another chemistry/slate, a shape disagreement or a
            non-positive amount.
        PropertyUnavailableError: for an unstable liquid screen or a missing bracket.
        SolverNotConvergedError: when no bracket exists or the refinement does not
            settle.
        OutOfRangeError: for a non-positive temperature.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t_si = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"T": t_si}.get, warnings)
    validate_chemistry(chemistry)
    components = list(components)
    if len(moles) != len(components):
        raise InvalidInputError(
            "moles",
            f"{len(components)} component(s) and {len(moles)} mole amount(s)",
        )
    initial = [_si(spec, "moles", value) for value in moles]
    validate_moles(components, initial)

    iterations = 0
    last_species: list[float] | None = None

    def evaluate(pressure: float) -> BubbleEvaluation:
        nonlocal iterations, last_species
        iterations += 1
        evaluation = evaluate_pressure(components, initial, t_si, pressure, last_species)
        last_species = list(evaluation.liquid_amounts)
        return evaluation

    pressure = 1.0e5
    low = evaluate(pressure)
    if abs(low.residual) <= BUBBLE_RESIDUAL_TOLERANCE:
        return _finish(low, initial, iterations, warnings)
    high: BubbleEvaluation | None = None
    lower: BubbleEvaluation | None = None
    if low.residual > 0.0:
        lower = low
        while True:
            pressure *= PRESSURE_SCAN_FACTOR
            if pressure > PRESSURE_HIGH_LIMIT:
                break
            upper = evaluate(pressure)
            if abs(upper.residual) <= BUBBLE_RESIDUAL_TOLERANCE:
                return _finish(upper, initial, iterations, warnings)
            if upper.residual < 0.0:
                high = upper
                break
            lower = upper
    else:
        high = low
        while True:
            pressure /= PRESSURE_SCAN_FACTOR
            if pressure < PRESSURE_LOW_LIMIT:
                break
            candidate = evaluate(pressure)
            if abs(candidate.residual) <= BUBBLE_RESIDUAL_TOLERANCE:
                return _finish(candidate, initial, iterations, warnings)
            if candidate.residual > 0.0:
                lower = candidate
                break
            high = candidate
    if lower is None or high is None:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a bubble-point pressure bracket",
            "the saturation residual does not change sign over the pressure scan",
        )

    a = lower.pressure
    b = high.pressure
    fa = lower.residual
    fb = high.residual
    for _ in range(BUBBLE_PRESSURE_ITERATIONS):
        denominator = fb - fa
        linear = (
            a - fa * (b - a) / denominator
            if abs(denominator) > 0.0 and math.isfinite(denominator)
            else 0.5 * (a + b)
        )
        candidate_pressure = linear if min(a, b) < linear < max(a, b) else 0.5 * (a + b)
        evaluation = evaluate(candidate_pressure)
        residual = evaluation.residual
        width = abs(b - a)
        if abs(
            residual
        ) <= BUBBLE_RESIDUAL_TOLERANCE or width <= BUBBLE_BRACKET_RELATIVE_TOLERANCE * max(
            abs(candidate_pressure), 1.0
        ):
            return _finish(evaluation, initial, iterations, warnings)
        if (residual > 0.0) == (fa > 0.0):
            a = candidate_pressure
            fa = residual
            fb *= 0.5
        else:
            b = candidate_pressure
            fb = residual
            fa *= 0.5
    raise SolverNotConvergedError(BUBBLE_PRESSURE_ITERATIONS, fb, BUBBLE_RESIDUAL_TOLERANCE)


__all__ = ["amine_electrolyte_bubble_pressure"]
