"""``eos.parahydrogen_conversion_heat`` - the heat between two para fractions.

Spec: ``specs/calcs/eos/parahydrogen_conversion_heat.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenConversionHeatResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import MOLAR_MASS_H2, rotational_energy

CALC_ID = "eos.parahydrogen_conversion_heat"


def parahydrogen_conversion_heat(
    initial_para_fraction: float, final_para_fraction: float, T: Q
) -> ParahydrogenConversionHeatResult:
    """The heat released when hydrogen converts between two para fractions at ``T``.

    Raises:
        OutOfRangeError: on a fraction outside ``[0, 1]`` or a non-positive temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "initial_para_fraction": initial_para_fraction,
        "final_para_fraction": final_para_fraction,
        "T": input_to_si(spec, "T", T),
    }
    apply_checks(checks.on_input, values.get, warnings)

    initial = rotational_energy(values["T"], initial_para_fraction)
    final_state = rotational_energy(values["T"], final_para_fraction)

    return ParahydrogenConversionHeatResult(
        heat=from_si((initial - final_state) / MOLAR_MASS_H2, "J/kg"),
        warnings=tuple(warnings),
    )
