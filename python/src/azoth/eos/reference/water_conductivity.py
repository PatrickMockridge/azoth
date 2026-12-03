"""``eos.water_conductivity`` - the pure water/steam thermal conductivity.

Spec: ``specs/calcs/eos/water_conductivity.toml``. The class selects its branch by
density alone and has no component guard.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WaterConductivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.water_conductivity"

_RHO_GAS_LIMIT = 25.0
_RHO_LIQ_LIMIT = 100.0
_STEAM_A0 = 0.00153
_STEAM_A1 = 5.20e-5
_STEAM_A2 = 2.80e-8
_LIQ_B0 = -0.2758
_LIQ_B1 = 4.612e-3
_LIQ_B2 = -5.545e-6


def water_conductivity(T: Q, density: Q) -> WaterConductivityResult:
    """The pure water or steam thermal conductivity.

    Args:
        T: absolute temperature.
        density: the phase's own mass density.

    Returns:
        The water or steam thermal conductivity, in ``W/(m*K)``.

    Raises:
        OutOfRangeError: if ``T`` is not positive or ``density`` is negative.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = water_conductivity(q(400.0, "K"), q(0.5454275184210251, "kg/m**3"))
        >>> round(r.k.magnitude, 16)
        0.02681
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "density": rho}.get, warnings)

    steam = _STEAM_A0 + _STEAM_A1 * t_si + _STEAM_A2 * t_si**2
    liquid = _LIQ_B0 + _LIQ_B1 * t_si + _LIQ_B2 * t_si**2
    if rho < _RHO_GAS_LIMIT:
        k = steam
    elif rho > _RHO_LIQ_LIMIT:
        k = liquid
    else:
        frac = (rho - _RHO_GAS_LIMIT) / (_RHO_LIQ_LIMIT - _RHO_GAS_LIMIT)
        k = steam + frac * (liquid - steam)
    if k < 1.0e-10:
        k = 1.0e-10
    apply_checks(checks.derived, lambda name: k if name == "k" else None, warnings)

    return WaterConductivityResult(k=from_si(k, "W/(m*K)"), warnings=tuple(warnings))
