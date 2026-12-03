"""``eos.wilke_lee_diffusivity`` - the Wilke-Lee gas pair diffusivity.

Spec: ``specs/calcs/eos/wilke_lee_diffusivity.toml``. The pair's Lennard-Jones
parameters are inputs, the Poling/BSL values the dispatch installs.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import WilkeLeeDiffusivityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.wilke_lee_diffusivity"


def wilke_lee_diffusivity(
    lj_energy: Q, lj_diameter: Q, pair_molar_mass: Q, T: Q, P: Q
) -> WilkeLeeDiffusivityResult:
    """A gas pair's binary diffusion coefficient.

    Args:
        lj_energy: the pair's Lennard-Jones energy over Boltzmann's constant.
        lj_diameter: the pair's collision diameter.
        pair_molar_mass: the pair's reduced molar mass.
        T: absolute temperature.
        P: absolute pressure.

    Returns:
        The pair's binary diffusion coefficient, in ``m**2/s``.

    Raises:
        InvalidInputError: if the diameter, energy or molar mass is not positive.
        OutOfRangeError: if ``T`` or ``P`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = wilke_lee_diffusivity(
        ...     q(281.0089678284307, "K"), q(4.2225e-10, "m"), q(0.025145411347517726, "kg/mol"),
        ...     q(300.0, "K"), q(2.0e6, "Pa"))
        >>> round(r.d.magnitude, 16)
        5.9023412520472e-07
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    energy_si = input_to_si(spec, "lj_energy", lj_energy)
    diameter_si = input_to_si(spec, "lj_diameter", lj_diameter)
    mass_si = input_to_si(spec, "pair_molar_mass", pair_molar_mass)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(
        checks.on_input,
        {"T": t_si, "P": p_si, "lj_diameter": diameter_si}.get,
        warnings,
    )

    if not (energy_si > 0.0 and diameter_si > 0.0 and mass_si > 0.0):
        raise InvalidInputError(
            "lj_energy", "the pair needs a positive Lennard-Jones energy, diameter and molar mass"
        )
    diameter_angstrom = diameter_si * 1.0e10
    mass_g = mass_si * 1000.0
    pressure = p_si / 1.0e5
    t_b = t_si / energy_si
    collision_integral = (
        1.06036 / t_b**0.15610
        + 0.19300 / math.exp(0.47635 * t_b)
        + 1.03587 / math.exp(1.52996 * t_b)
        + 1.76474 / math.exp(3.89411 * t_b)
    )
    coefficient = (
        (3.03 - 0.98 / math.sqrt(mass_g))
        * 1.0e-3
        * t_si**1.5
        / (pressure * math.sqrt(mass_g) * diameter_angstrom**2 * collision_integral)
    )
    d = coefficient * 1.0e-4
    apply_checks(checks.derived, lambda name: d if name == "d" else None, warnings)

    return WilkeLeeDiffusivityResult(d=from_si(d, "m**2/s"), warnings=tuple(warnings))
