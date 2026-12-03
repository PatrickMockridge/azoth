"""``eos.muzny_viscosity`` - normal-hydrogen viscosity from the Muzny correlation.

Spec: ``specs/calcs/eos/muzny_viscosity.toml``. The density is the Leachman hydrogen
density, which the class reads with ``getDensity_Leachman()``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MuznyViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.muzny_viscosity"

_TC = 33.145
_RHO_SC = 90.909090909
_M = 2.01588
_SIGMA = 0.297
_EPSILON_KB = 30.41
_A = (2.09630e-1, -4.55274e-1, 1.43602e-1, -3.35325e-2, 2.76981e-3)
_B = (-0.1870, 2.4871, 3.7151, -11.0972, 9.0965, -3.8292, 0.5166)
_C = (0.0, 6.43449673, 4.56334068e-2, 2.32797868e-1, 9.58326120e-1, 1.27941189e-1, 3.63576595e-1)


def muzny_base(temperature: float, density: float) -> float:
    """The base Muzny evaluate, in Pa*s before the class's 1e-6 conversion."""
    tr = temperature / _TC
    rho_r = density / _RHO_SC
    t_star = temperature / _EPSILON_KB
    log_t = math.log(t_star)
    sstar = math.exp(sum(coefficient * log_t**i for i, coefficient in enumerate(_A)))
    bstar = sum(coefficient * t_star ** (-i) for i, coefficient in enumerate(_B))
    b_eta = bstar * _SIGMA**3
    eta0 = 0.021357 * math.sqrt(_M * temperature) / (_SIGMA**2 * sstar)
    eta1 = b_eta * eta0
    return (
        eta0
        + eta1 * density
        + _C[1]
        * rho_r**2
        * math.exp(_C[2] * tr + _C[3] / tr + (_C[4] * rho_r**2) / (_C[5] + tr) + _C[6] * rho_r**6)
    )


def muzny_viscosity(component: str, T: Q, density_leachman: Q) -> MuznyViscosityResult:
    """The normal-hydrogen viscosity of the Muzny correlation.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        density_leachman: the Leachman hydrogen density at the state.

    Returns:
        The hydrogen dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not hydrogen.
        OutOfRangeError: if ``T`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = muzny_viscosity("hydrogen", q(300.0, "K"), q(0.803472792021696, "kg/m**3"))
        >>> round(r.mu.magnitude, 16)
        8.9561390423844e-06
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho_si = input_to_si(spec, "density_leachman", density_leachman)
    apply_checks(
        checks.on_input,
        {"T": t_si, "density_leachman": rho_si}.get,
        warnings,
    )

    if component.lower() != "hydrogen":
        raise InvalidInputError(
            "component", f"`{component}` is not hydrogen; Muzny supports pure hydrogen only"
        )

    mu = muzny_base(t_si, rho_si) * 1.0e-6
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return MuznyViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
