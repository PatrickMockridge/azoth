"""``eos.kta_viscosity`` - helium viscosity from the KTA correlation.

Spec: ``specs/calcs/eos/kta_viscosity.toml``. ``KTAViscosityMethod`` refuses every
component but helium; the name is an input so the guard is part of the contract.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import KtaViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.kta_viscosity"


def kta_viscosity(component: str, T: Q) -> KtaViscosityResult:
    """The helium dynamic viscosity of the KTA correlation.

    The correlation is a function of temperature alone; the class refuses any name
    other than ``helium``.

    Args:
        component: the phase's single component name.
        T: absolute temperature.

    Returns:
        The helium dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not helium.
        OutOfRangeError: if ``T`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = kta_viscosity("helium", q(300.0, "K"))
        >>> round(r.mu.magnitude, 16)
        1.9912419370907e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    apply_checks(checks.on_input, {"T": t_si}.get, warnings)

    if component.lower() != "helium":
        raise InvalidInputError(
            "component", f"`{component}` is not helium; KTA viscosity supports pure helium only"
        )

    mu = 3.674e-7 * t_si**0.7
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return KtaViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
