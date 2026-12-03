"""``eos.muzny_mod_viscosity`` - the modified Muzny hydrogen viscosity.

Spec: ``specs/calcs/eos/muzny_mod_viscosity.toml``. The class reads NeqSim's bara
pressure divided by ten, so the corrections see MPa; the input is SI Pa.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MuznyModViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.muzny_viscosity import muzny_base

CALC_ID = "eos.muzny_mod_viscosity"


def muzny_mod_viscosity(component: str, T: Q, P: Q, density_leachman: Q) -> MuznyModViscosityResult:
    """The corrected normal-hydrogen viscosity.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        P: absolute pressure; the kernel converts it to the MPa the corrections read.
        density_leachman: the Leachman hydrogen density at the state.

    Returns:
        The corrected hydrogen dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not hydrogen.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = muzny_mod_viscosity(
        ...     "hydrogen", q(300.0, "K"), q(1.0e6, "Pa"), q(0.803472792021696, "kg/m**3"))
        >>> round(r.mu.magnitude, 16)
        8.9084808475024e-06
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    rho_si = input_to_si(spec, "density_leachman", density_leachman)
    apply_checks(
        checks.on_input,
        {"T": t_si, "P": p_si, "density_leachman": rho_si}.get,
        warnings,
    )

    if component.lower() != "hydrogen":
        raise InvalidInputError(
            "component", f"`{component}` is not hydrogen; Muzny supports pure hydrogen only"
        )

    pressure = p_si / 1.0e6
    eta = muzny_base(t_si, rho_si)
    a = 0.002 * pressure * math.pow(405.0 / t_si, 4.6) + 0.173 * (
        1.0 + 0.05 / (1.0 + math.exp(-0.5 * (pressure - 20.0)))
    )
    b = 0.13 * (1.0 / (1.0 + math.exp(0.5 * (t_si - 405.0)))) + 0.1 * (
        1.0 / (1.0 + math.exp(-0.05 * (t_si - 390.0)))
    ) * (1.0 + 2.0 / (1.0 + math.exp(0.9 * (pressure - 17.0))))
    c = 0.5 * (1.0 - 1.0 / (1.0 + math.exp(t_si - 355.0))) * (
        1.0 - 1.0 / (1.0 + math.exp(-0.3 * (pressure - 10.0)))
    ) * math.pow(t_si / 600.0, 2.5) - 0.15 * (
        1.0 - 1.0 / (1.0 + math.exp(0.8 * (pressure - 19.0)))
    ) * (420.0 / t_si) * (1.0 - 1.0 / (1.0 + math.exp(t_si - 415.0)))
    mu = (eta - a + b - c) * 1.0e-6
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return MuznyModViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
