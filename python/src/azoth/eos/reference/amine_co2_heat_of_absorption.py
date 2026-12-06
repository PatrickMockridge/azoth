"""``eos.amine_co2_heat_of_absorption`` - the differential CO2 heat of absorption.

Spec: ``specs/calcs/eos/amine_co2_heat_of_absorption.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineCo2HeatOfAbsorptionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import KILOJOULES_PER_MOLE, co2_heat, heat_amine

CALC_ID = "eos.amine_co2_heat_of_absorption"


def amine_co2_heat_of_absorption(
    amine_type: str, amine_mass_fraction: float, co2_loading: float, T: Q
) -> AmineCo2HeatOfAbsorptionResult:
    """The differential heat released per mole of CO2 absorbed, at the stated state.

    Raises:
        InvalidInputError: on an unknown amine, a non-finite input, or a non-finite
            heat.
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

    heat = (
        co2_heat(kind, values["amine_mass_fraction"], values["co2_loading"], values["T"])
        * KILOJOULES_PER_MOLE
    )
    if not math.isfinite(heat):
        raise InvalidInputError(
            "co2_loading", "the class's correlation produced a non-finite heat of absorption"
        )

    return AmineCo2HeatOfAbsorptionResult(
        heat=from_si(heat, "J/mol"),
        warnings=tuple(warnings),
    )
