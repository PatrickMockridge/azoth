"""``eos.methane_bwr32_phase`` - NeqSim's methane BWR32 pressure-density state."""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MethaneBwr32PhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "eos.methane_bwr32_phase"

GAMMA = 0.0096
R_L_BAR = 0.08205616
_N = (
    -1.84e-2,
    1.051016206,
    1.61e1,
    8.48e2,
    -4.27e4,
    7.66e-4,
    -4.84e-1,
    8.52e1,
    -1.66e4,
    -3.75e-5,
    2.86e-2,
    -2.868528597,
    1.19e-4,
    -8.53e-3,
    3.836506384,
    2.50e-5,
    5.80e-6,
    -7.16e-3,
    1.26e-4,
    2.22e4,
    -1.48e6,
    5.05e1,
    1.64e6,
    2.13e-1,
    3.78e1,
    -1.19e-5,
    -3.16e1,
    -4.10e-6,
    1.49e-3,
    3.15e-9,
    -2.17e-6,
    2.40e-5,
)


def _calc_pressure(density: float, temperature: float) -> float:
    rho = density
    t = temperature
    exponential = math.exp(-GAMMA * rho * rho)
    return (
        rho * R_L_BAR * t
        + rho**2 * (_N[0] * t + _N[1] * math.sqrt(t) + _N[2] + _N[3] / t + _N[4] / t**2)
        + rho**3 * (_N[5] * t + _N[6] + _N[7] / t + _N[8] / t**2)
        + rho**4 * (_N[9] * t + _N[10] + _N[11] / t)
        + rho**5 * _N[12]
        + rho**6 * (_N[13] / t + _N[14] / t**2)
        + rho**7 * _N[15] / t
        + rho**8 * (_N[16] / t + _N[17] / t**2)
        + rho**9 * _N[18] / t**2
        + rho**3 * (_N[19] / t**2 + _N[20] / t**3) * exponential
        + rho**5 * (_N[21] / t**2 + _N[22] / t**4) * exponential
        + rho**7 * (_N[23] / t**2 + _N[24] / t**3) * exponential
        + rho**9 * (_N[25] / t**2 + _N[26] / t**4) * exponential
        + rho**11 * (_N[27] / t**2 + _N[28] / t**3) * exponential
        + rho**13 * (_N[29] / t**2 + _N[30] / t**3 + _N[31] / t**4) * exponential
        + 0.01325
    )


def _ratio(numerator: float, denominator: float) -> float:
    if denominator == 0.0:
        return math.copysign(math.inf, numerator)
    return numerator / denominator


def _solve_density(pressure_bar: float, temperature: float, liquid: bool) -> float:
    density = 1.0 if liquid else 0.04
    error = 0.0
    old_error = 1.0
    old_density = 1.0
    derivative = 0.0
    for iteration in range(200):
        if iteration < 3:
            density -= error / 1000.0
        else:
            density -= _ratio(error, derivative)
        current = density
        error = _calc_pressure(current, temperature) - pressure_bar
        derivative = _ratio(error - old_error, current - old_density)
        old_error = error
        old_density = current
        if abs(error) <= 1.0e-10 and math.isfinite(density) and density > 0.0:
            return density
        if not math.isfinite(density):
            break
    raise SolverNotConvergedError(200, error, 1.0e-10)


def methane_bwr32_phase(T: Q, P: Q, root: str = "gas") -> MethaneBwr32PhaseResult:
    """The methane BWR32 density and pressure at a temperature, pressure and solver flag."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t, "P": p}.get, warnings)
    if root not in ("gas", "liquid"):
        raise InvalidInputError("root", f"{root!r} is not a root; use 'gas' or 'liquid'")

    pressure_bar = p / 1.0e5
    density = _solve_density(pressure_bar, t, root == "liquid")
    pressure = _calc_pressure(density, t)
    z = pressure / (density * R_L_BAR * t)
    rho = density * 1000.0
    return MethaneBwr32PhaseResult(
        z_factor=z,
        molar_density=from_si(rho, "mol/m**3"),
        molar_volume=from_si(1.0 / rho, "m**3/mol"),
        pressure=from_si(pressure * 1.0e5, "Pa"),
        warnings=tuple(warnings),
    )
