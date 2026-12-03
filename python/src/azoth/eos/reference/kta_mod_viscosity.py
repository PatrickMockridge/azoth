"""``eos.kta_mod_viscosity`` - helium viscosity from the KTA modified correlation.

Spec: ``specs/calcs/eos/kta_mod_viscosity.toml``. The class reads NeqSim's bara
pressure and compares it with a constant labelled MPa; the unit mismatch is carried.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import KtaModViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.kta_mod_viscosity"


def kta_mod_viscosity(component: str, T: Q, P: Q) -> KtaModViscosityResult:
    """The helium dynamic viscosity of the modified KTA correlation.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        P: absolute pressure; the kernel converts it to the bara the class reads.

    Returns:
        The helium dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not helium.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = kta_mod_viscosity("helium", q(300.0, "K"), q(1.0e6, "Pa"))
        >>> round(r.mu.magnitude, 16)
        1.9934241090775e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    if component.lower() != "helium":
        raise InvalidInputError(
            "component", f"`{component}` is not helium; KTA viscosity supports pure helium only"
        )

    pressure = p_si / 1.0e5
    a = (2.0 - t_si / 300.0) ** 5.05
    b = (2.0 - 300.0 / t_si) ** 2 - 1.0
    c = (1.0 - 0.3 / (1.0 + math.exp(-0.5 * (t_si - 450.0)))) / (
        1.0 + math.exp(-0.5 * (t_si - 377.0))
    ) - 1.5 / (1.0 + math.exp(-0.5 * (t_si - 572.0)))
    mu = 1.0e-7 * (
        3.817 * math.pow(t_si, 0.6938)
        + math.pow(pressure, a) / (t_si * 0.22832)
        + math.exp(-((t_si - 325.0) ** 2) / 1000.0)
        * (math.pow(pressure / 25.0, 2.7) - math.pow(t_si, b))
        - c
    )
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return KtaModViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
