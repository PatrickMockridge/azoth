"""``eos.co2_viscosity`` - the Laesecke-Muzny pure-CO2 background viscosity.

Spec: ``specs/calcs/eos/co2_viscosity.toml``. The class's Span-Wagner recovery for an
invalid density is outside this id's contract; the density is the flashed phase's.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Co2ViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.co2_viscosity"

_MOLAR_MASS = 0.0440095
_GAS_CONSTANT = 8.314462618
_TRIPLE_TEMPERATURE = 216.592
_TRIPLE_LIQUID_DENSITY = 1178.53
_ENERGY_SCALE = 200.76
_LENGTH_SCALE = 0.378421e-9
_RESIDUAL_SCALE = (
    _TRIPLE_LIQUID_DENSITY ** (2.0 / 3.0)
    * math.sqrt(_GAS_CONSTANT * _TRIPLE_TEMPERATURE)
    / (_MOLAR_MASS ** (1.0 / 6.0) * 84446887.43579945)
)
_VIRIAL_SCALE = 6.02214076e23 * _LENGTH_SCALE**3 / _MOLAR_MASS


def _dilute_viscosity(temperature: float) -> float:
    cube_root = temperature ** (1.0 / 3.0)
    sixth_root = math.sqrt(cube_root)
    square_root = math.sqrt(temperature)
    denominator = (
        1749.354893188350
        - 369.069300007128 * sixth_root
        + 5423856.34887691 * math.exp(-2.21283852168356 * cube_root)
        + (-269503.247933569 + 73145.021531826 * cube_root) * math.exp(-cube_root)
        + 5.34368649509278 * square_root
    )
    return float(0.0010055 * square_root / denominator)


def co2_viscosity(component: str, T: Q, P: Q, density: Q) -> Co2ViscosityResult:
    """The pure-CO2 background dynamic viscosity.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        P: absolute pressure.
        density: the flashed phase's mass density.

    Returns:
        The pure-CO2 background viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not CO2 or the density is not positive.
        OutOfRangeError: if ``T`` is outside 100-2000 K or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = co2_viscosity(
        ...     "CO2", q(300.0, "K"), q(5.0e6, "Pa"), q(127.07298656302324, "kg/m**3"))
        >>> round(r.mu.magnitude, 16)
        1.6574303063108e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    rho = input_to_si(spec, "density", density)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si, "density": rho}.get, warnings)

    if component.upper() != "CO2":
        raise InvalidInputError(
            "component", f"`{component}` is not CO2; the CO2 viscosity model supports pure CO2 only"
        )
    if not math.isfinite(rho) or rho <= 0.0:
        raise InvalidInputError("density", "the CO2 viscosity needs a finite positive mass density")

    dilute = _dilute_viscosity(t_si)
    u = math.pow(_ENERGY_SCALE / t_si, 0.25)
    reduced_virial = (
        -19.572881
        + u
        * (
            219.73999
            + u
            * (-1015.3226 + u * (2471.0125 + u * (-3375.1717 + u * (2491.6597 - u * 787.26086))))
        )
        + 14.085455 * u**10
        - 0.34664158 * u**22
    )
    initial_density = dilute * _VIRIAL_SCALE * reduced_virial * rho
    reduced_temperature = t_si / _TRIPLE_TEMPERATURE
    reduced_density = rho / _TRIPLE_LIQUID_DENSITY
    residual = _RESIDUAL_SCALE * (
        0.360603235428487 * reduced_temperature * reduced_density**3
        + (reduced_density**2 + reduced_density**8.06282737481277)
        / (reduced_temperature - 0.121550806591497)
    )
    mu = dilute + initial_density + residual
    if not math.isfinite(mu) or mu <= 0.0:
        raise InvalidInputError(
            "density", "the CO2 viscosity parameters produce a nonfinite or nonpositive result"
        )
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return Co2ViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
