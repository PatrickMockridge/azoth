"""``eos.hydrogen_conductivity`` - the normal-hydrogen thermal conductivity.

Spec: ``specs/calcs/eos/hydrogen_conductivity.toml``. The class has no component guard;
it is auto-installed only for a pure hydrogen phase.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrogenConductivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.hydrogen_conductivity"

_RHOC_H2 = 31.26
_A0 = -0.002249
_A1 = 0.075188
_A2 = -0.005123
_A3 = 1.7375e-4
_ALPHA_RHO = 0.18


def hydrogen_conductivity(T: Q, density: Q) -> HydrogenConductivityResult:
    """The normal-hydrogen thermal conductivity.

    Args:
        T: absolute temperature.
        density: the phase's own mass density.

    Returns:
        The normal-hydrogen thermal conductivity, in ``W/(m*K)``.

    Raises:
        OutOfRangeError: if ``T`` is not positive or ``density`` is negative.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = hydrogen_conductivity(q(300.0, "K"), q(0.8040703609106505, "kg/m**3"))
        >>> round(r.k.magnitude, 16)
        0.18274143692282271
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "density": rho}.get, warnings)

    tau = t_si / 100.0
    dilute = _A0 + _A1 * tau + _A2 * tau**2 + _A3 * tau**3
    k = dilute * (1.0 + _ALPHA_RHO * rho / _RHOC_H2)
    if k < 1.0e-10:
        k = 1.0e-10
    apply_checks(checks.derived, lambda name: k if name == "k" else None, warnings)

    return HydrogenConductivityResult(k=from_si(k, "W/(m*K)"), warnings=tuple(warnings))
