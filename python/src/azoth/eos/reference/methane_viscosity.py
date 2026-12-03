"""``eos.methane_viscosity`` - pure-methane viscosity from the corrected LBC form.

Spec: ``specs/calcs/eos/methane_viscosity.toml``. The class has its own LBC base, not
``eos.lbc_viscosity``: no aqueous branch, and the corrections read bara/10 as MPa.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MethaneViscosityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.methane_viscosity"

_DENSE = (0.10230, 0.023364, 0.058533, -0.040758, 0.0093324)


def methane_viscosity(
    component: str,
    T: Q,
    P: Q,
    density: Q,
    tc: Q,
    pc: Q,
    molar_mass: Q,
    critical_volume: Q,
) -> MethaneViscosityResult:
    """The corrected pure-methane viscosity.

    Args:
        component: the phase's single component name.
        T: absolute temperature.
        P: absolute pressure; the kernel converts it to the MPa the corrections read.
        density: the phase's physical mass density.
        tc: methane's critical temperature.
        pc: methane's critical pressure.
        molar_mass: methane's molar mass.
        critical_volume: methane's critical volume.

    Returns:
        The corrected methane dynamic viscosity, in ``Pa*s``.

    Raises:
        InvalidInputError: if ``component`` is not methane.
        OutOfRangeError: if ``T``, ``P`` or ``critical_volume`` is not positive.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = methane_viscosity(
        ...     "methane", q(300.0, "K"), q(1.0e6, "Pa"), q(6.539023440399358, "kg/m**3"),
        ...     q(190.56, "K"), q(4.599e6, "Pa"), q(0.016043, "kg/mol"), q(9.9e-5, "m**3/mol"))
        >>> round(r.mu.magnitude, 16)
        1.1279185501973e-05
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    tc_si = input_to_si(spec, "tc", tc)
    pc_si = input_to_si(spec, "pc", pc)
    m_si = input_to_si(spec, "molar_mass", molar_mass)
    vc_si = input_to_si(spec, "critical_volume", critical_volume)
    rho = input_to_si(spec, "density", density)
    apply_checks(
        checks.on_input,
        {"T": t_si, "P": p_si, "critical_volume": vc_si}.get,
        warnings,
    )

    if component.lower() != "methane":
        raise InvalidInputError(
            "component",
            f"`{component}` is not methane; the methane viscosity model supports pure methane only",
        )

    pressure = p_si / 1.0e5
    pressure_mpa = pressure / 10.0
    m_g = m_si * 1000.0
    vc_cm3 = vc_si * 1.0e6
    tr = t_si / tc_si
    temp2 = tc_si ** (1.0 / 6.0) / (math.sqrt(m_g) * (pc_si / 1.0e5) ** (2.0 / 3.0))
    low_pressure = (
        34.0e-5 / temp2 * tr**0.94
        if tr < 1.5
        else 17.78e-5 / temp2 * (4.58 * tr - 1.67) ** (5.0 / 8.0)
    )
    crit_density = 1.0 / vc_cm3
    eps = tc_si ** (1.0 / 6.0) * m_g ** (-1.0 / 2.0) * (pc_si / 1.0e5) ** (-2.0 / 3.0)
    reduced_density = rho / m_si / crit_density / 1.0e6
    numb = sum(coefficient * reduced_density**i for i, coefficient in enumerate(_DENSE))
    viscosity_lbc = ((-1.0e-4 + numb**4) / eps + low_pressure) / 1.0e3

    if t_si >= 345.0:
        term_a = 1.1 * (t_si / 345.0 - 1.0) ** 1.2
    else:
        term_a = (
            0.64
            * (t_si / 345.0 - 1.0)
            * (
                1.0
                - 0.4
                * math.exp(-((t_si - 298.15) ** 2) / 100.0)
                / (1.0 + math.exp(-(pressure_mpa - 21.0)))
            )
        )
    a = 1.0e-6 * (
        term_a
        + 0.27
        * math.exp(-((t_si - 430.0) ** 2) / 9000.0)
        * math.exp(-((pressure_mpa - 21.0) ** 2) / 35.0)
        / (1.0 + math.exp(-(pressure_mpa - 15.0)))
    )
    b = 1.0e-8 * (
        1.2
        * (300.0 / t_si) ** 3
        * pressure_mpa**1.2
        / (1.0 + math.exp(-0.6 * (pressure_mpa - 20.0)))
        + 30.0 * (1.0 - t_si / 400.0) * math.exp(-((pressure_mpa - 15.0) ** 2) / 20.0)
        + 13.0 * math.exp(-((pressure_mpa - 12.8) ** 2) / 7.0)
    )
    c = 1.0e-8 * (
        1.0
        / (1.0 + math.exp(pressure_mpa - 15.0))
        * (
            2.0 * pressure_mpa * math.exp(-((t_si - 375.0) ** 2) / 10000.0)
            + 8.0 * (pressure_mpa / 4.0 - 1.0)
        )
        + 10.0
        * math.exp(-((t_si - 260.0) ** 2) / 300.0)
        / (1.0 + math.exp(0.9 * (pressure_mpa - 12.0)))
    )
    d = 1.0e-6 * (
        0.62 * (1.0 - t_si / 430.0) / (1.0 + math.exp(-0.5 * (pressure_mpa - 26.0)))
        + 0.306 * math.exp(-((t_si - 270.0) ** 2) / 50.0) / (1.0 + math.exp(-(pressure_mpa - 25.0)))
        - (265.2 / t_si)
        * math.exp(-((t_si - 270.0) ** 2) / 160.0)
        / (1.0 + math.exp(-0.5 * (pressure_mpa - 25.0)))
    )
    mu = viscosity_lbc + a - b + c - d
    apply_checks(checks.derived, lambda name: mu if name == "mu" else None, warnings)

    return MethaneViscosityResult(mu=from_si(mu, "Pa*s"), warnings=tuple(warnings))
