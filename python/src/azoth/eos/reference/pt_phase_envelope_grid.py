"""``eos.pt_phase_envelope_grid`` - NeqSim's PT envelope by a beta grid.

Spec: ``specs/models/eos/pt_phase_envelope_grid.toml``

``PTphaseEnvelopeNew3`` fills a pressure/temperature grid with TP flashes, finds every
temperature where the vapour fraction crosses one on each isobar, refines it by five
bisections on ``0.9999999``, and reports the highest pressure and temperature.
NeqSim's temperatures are Celsius; the model's inputs are kelvin.
"""

from __future__ import annotations

import math
from collections.abc import Callable

from azoth import _models_gen, ureg
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Phase, PtPhaseEnvelopeGridResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._phase_boundary import _check_composition
from azoth.eos.reference.pt_flash import _pt_flash

MODEL_ID = "eos.pt_phase_envelope_grid"

TARGET_BETA = 0.999_999_9
BISECTION_TOLERANCE = 1.0e-8
BISECTION_ITERATIONS = 5


def pt_phase_envelope_grid(
    mixture: Mixture,
    z: list[float],
    min_pressure: Q,
    max_pressure: Q,
    min_temperature: Q,
    max_temperature: Q,
    pressure_step: Q,
    temperature_step: Q,
) -> PtPhaseEnvelopeGridResult:
    """The PT envelope of a mixture on a user-given grid."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    p_min = input_to_si(spec, "min_pressure", min_pressure)
    p_max = input_to_si(spec, "max_pressure", max_pressure)
    t_min = input_to_si(spec, "min_temperature", min_temperature)
    t_max = input_to_si(spec, "max_temperature", max_temperature)
    dp = input_to_si(spec, "pressure_step", pressure_step)
    dt = input_to_si(spec, "temperature_step", temperature_step)
    apply_checks(
        checks.on_input,
        {
            "min_pressure": p_min,
            "max_pressure": p_max,
            "min_temperature": t_min,
            "max_temperature": t_max,
            "pressure_step": dp,
            "temperature_step": dt,
        }.get,
        warnings,
    )
    _check_composition(list(z), len(mixture), "z")
    for name, value in (("pressure_step", dp), ("temperature_step", dt)):
        if not math.isfinite(value) or value <= 0.0:
            raise InvalidInputError(name, f"a grid step must be positive and finite; got {value}")
    if p_max < p_min or t_max < t_min:
        raise InvalidInputError("range", "the grid's maximum must not be below its minimum")

    n_p = round((p_max - p_min) / dp) + 1
    n_t = round((t_max - t_min) / dt) + 1
    if n_p <= 0 or n_t <= 0:
        raise InvalidInputError("range", "the grid has no cells at these bounds and steps")

    flash_evaluations = 0

    def beta_at(pressure: float, temperature: float) -> float:
        nonlocal flash_evaluations
        flash_evaluations += 1
        try:
            result = _pt_flash(
                mixture,
                ureg.Quantity(temperature, "K"),
                ureg.Quantity(pressure, "Pa"),
                list(z),
                strict=False,
            )[0]
        except Exception:
            return math.nan
        if result.phase == Phase.TWO_PHASE:
            if result.vapour_fraction is None:
                return math.nan
            return result.vapour_fraction
        # The class's `getBeta()` is the single phase's own beta - one.
        return 1.0

    def pressure_at(i: int) -> float:
        return p_min + dp * i

    def temperature_at(j: int) -> float:
        return t_min + dt * j

    betta = [[beta_at(pressure_at(i), temperature_at(j)) for i in range(n_p)] for j in range(n_t)]

    boundary_pressure: list[float] = []
    boundary_temperature: list[float] = []
    boundary_vapour_fraction: list[float] = []
    for i in range(n_p):
        p = pressure_at(i)
        for j in range(1, n_t):
            previous = betta[j - 1][i]
            current = betta[j][i]
            if math.isnan(previous) or math.isnan(current):
                continue
            crosses = (previous >= 1.0 and current < 1.0) or (previous < 1.0 and current >= 1.0)
            if not crosses:
                continue
            transition = _refine(beta_at, p, temperature_at(j - 1), temperature_at(j))
            if transition is None:
                continue
            boundary_pressure.append(p)
            boundary_temperature.append(transition)
            boundary_vapour_fraction.append(beta_at(p, transition))

    cricondenbar = max(boundary_pressure) if boundary_pressure else math.nan
    cricondentherm = max(boundary_temperature) if boundary_temperature else math.nan
    return PtPhaseEnvelopeGridResult(
        boundary_pressure=tuple(from_si(p, "Pa") for p in boundary_pressure),
        boundary_temperature=tuple(from_si(t, "K") for t in boundary_temperature),
        boundary_vapour_fraction=tuple(boundary_vapour_fraction),
        cricondenbar_pressure=from_si(cricondenbar, "Pa"),
        cricondentherm_temperature=from_si(cricondentherm, "K"),
        flash_evaluations=flash_evaluations,
        warnings=tuple(warnings),
    )


def _refine(
    beta_at: Callable[[float, float], float], p: float, low: float, high: float
) -> float | None:
    """The class's five bisections on ``beta - 0.9999999``."""
    f_low = beta_at(p, low) - TARGET_BETA
    f_high = beta_at(p, high) - TARGET_BETA
    if math.isnan(f_low) or math.isnan(f_high) or f_low * f_high > 0.0:
        return None
    lo = low
    hi = high
    for _ in range(BISECTION_ITERATIONS):
        mid = 0.5 * (lo + hi)
        f_mid = beta_at(p, mid) - TARGET_BETA
        if abs(f_mid) < BISECTION_TOLERANCE:
            return mid
        if math.isnan(f_mid):
            return None
        if f_low * f_mid <= 0.0:
            hi = mid
        else:
            lo = mid
            f_low = f_mid
    return 0.5 * (lo + hi)


__all__ = ["pt_phase_envelope_grid"]
