"""``eos.co2_conductivity`` - the pure-CO2 thermal conductivity polynomial.

Spec: ``specs/calcs/eos/co2_conductivity.toml``. The density is the phase's own; the
class's Span-Wagner recovery for an invalid density is outside this id's contract.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Co2ConductivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.co2_conductivity"

_COEFFICIENTS = (
    -1.70653834e-06,
    -5.03800651e-05,
    6.23697410e-04,
    9.09038459e-07,
    -5.45907442e-06,
    9.77177861e-07,
    -2.73923936e-09,
    1.61311567e-08,
    -1.16449736e-09,
    -1.51624815e-09,
    2.98898239e-12,
    -1.60039050e-11,
    -1.39252024e-12,
    2.06650460e-12,
    4.96560727e-13,
)


def co2_conductivity(component: str, T: Q, density: Q) -> Co2ConductivityResult:
    """The pure-CO2 thermal conductivity.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        density: the phase's own mass density.

    Returns:
        The pure-CO2 thermal conductivity, in ``W/(m*K)``.

    Raises:
        InvalidInputError: if ``component`` is not CO2.
        OutOfRangeError: if ``T`` is not positive or ``density`` is outside ``(0, 1e6]``.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = co2_conductivity("CO2", q(300.0, "K"), q(127.07298656302324, "kg/m**3"))
        >>> round(r.k.magnitude, 16)
        0.0240745294534972
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "density": rho}.get, warnings)

    if component.upper() != "CO2":
        raise InvalidInputError(
            "component",
            f"`{component}` is not CO2; the CO2 conductivity model supports pure CO2 only",
        )
    if not rho > 0.0:
        raise InvalidInputError(
            "density", "the CO2 conductivity needs a finite positive mass density"
        )

    c = _COEFFICIENTS
    k = (
        c[0]
        + c[1] * t_si
        + c[2] * rho
        + c[3] * t_si**2
        + c[4] * t_si * rho
        + c[5] * rho**2
        + c[6] * t_si**3
        + c[7] * t_si**2 * rho
        + c[8] * t_si * rho**2
        + c[9] * rho**3
        + c[10] * t_si**4
        + c[11] * t_si**3 * rho
        + c[12] * t_si**2 * rho**2
        + c[13] * t_si * rho**3
        + c[14] * rho**4
    )
    apply_checks(checks.derived, lambda name: k if name == "k" else None, warnings)

    return Co2ConductivityResult(k=from_si(k, "W/(m*K)"), warnings=tuple(warnings))
