"""``eos.parahydrogen_normal_conversion_heat`` - normal-to-equilibrium conversion heat.

Spec: ``specs/calcs/eos/parahydrogen_normal_conversion_heat.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenNormalConversionHeatResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import (
    MOLAR_MASS_H2,
    NORMAL_PARA_FRACTION,
    equilibrium_para_fraction,
    rotational_energy,
)

CALC_ID = "eos.parahydrogen_normal_conversion_heat"


def parahydrogen_normal_conversion_heat(
    T: Q,
) -> ParahydrogenNormalConversionHeatResult:
    """The heat released when normal hydrogen converts to the equilibrium composition.

    Raises:
        OutOfRangeError: on a non-positive temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    initial = rotational_energy(values["T"], NORMAL_PARA_FRACTION)
    final_state = rotational_energy(values["T"], equilibrium_para_fraction(values["T"]))

    return ParahydrogenNormalConversionHeatResult(
        heat=from_si((initial - final_state) / MOLAR_MASS_H2, "J/kg"),
        warnings=tuple(warnings),
    )
