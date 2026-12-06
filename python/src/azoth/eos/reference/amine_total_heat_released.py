"""``eos.amine_total_heat_released`` - the 50-step total CO2 heat per mole of amine.

Spec: ``specs/calcs/eos/amine_total_heat_released.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineTotalHeatReleasedResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import KILOJOULES_PER_MOLE, heat_amine, total_heat

CALC_ID = "eos.amine_total_heat_released"


def amine_total_heat_released(
    amine_type: str, amine_mass_fraction: float, co2_loading: float, T: Q
) -> AmineTotalHeatReleasedResult:
    """The total heat released up to the stated co2_loading, positive, per mole of amine.

    Raises:
        InvalidInputError: on an unknown amine, a non-finite input, or a non-finite
            total.
        OutOfRangeError: on a non-positive absolute temperature.
    """
    kind = heat_amine(amine_type)
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "amine_mass_fraction": amine_mass_fraction,
        "co2_loading": co2_loading,
        "T": input_to_si(spec, "T", T),
    }
    apply_checks(checks.on_input, values.get, warnings)

    if not all(math.isfinite(value) for value in values.values()):
        raise InvalidInputError(
            "co2_loading", "the class requires finite concentration, loading and temperature"
        )

    total = (
        total_heat(kind, values["amine_mass_fraction"], values["co2_loading"], values["T"])
        * KILOJOULES_PER_MOLE
    )
    if not math.isfinite(total):
        raise InvalidInputError(
            "co2_loading", "the class's integral produced a non-finite total heat"
        )

    return AmineTotalHeatReleasedResult(
        total_heat=from_si(total, "J/mol"),
        warnings=tuple(warnings),
    )
