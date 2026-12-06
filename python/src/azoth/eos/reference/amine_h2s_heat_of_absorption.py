"""``eos.amine_h2s_heat_of_absorption`` - the H2S heat of absorption.

Spec: ``specs/calcs/eos/amine_h2s_heat_of_absorption.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineH2sHeatOfAbsorptionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import KILOJOULES_PER_MOLE, h2s_heat

CALC_ID = "eos.amine_h2s_heat_of_absorption"


def amine_h2s_heat_of_absorption(T: Q) -> AmineH2sHeatOfAbsorptionResult:
    """The heat released per mole of H2S absorbed, at the stated temperature.

    Raises:
        InvalidInputError: on a non-finite temperature or a non-finite heat.
        OutOfRangeError: on a non-positive absolute temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    if not math.isfinite(values["T"]):
        raise InvalidInputError("T", "the class requires a finite temperature")

    heat = h2s_heat(values["T"]) * KILOJOULES_PER_MOLE
    if not math.isfinite(heat):
        raise InvalidInputError(
            "T", "the class's correlation produced a non-finite heat of absorption"
        )

    return AmineH2sHeatOfAbsorptionResult(
        heat=from_si(heat, "J/mol"),
        warnings=tuple(warnings),
    )
