"""``eos.amine_co2_partial_pressure`` - the Kent-Eisenberg CO2 partial pressure.

Spec: ``specs/calcs/eos/amine_co2_partial_pressure.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineCo2PartialPressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import co2_partial_pressure, solubility_amine

CALC_ID = "eos.amine_co2_partial_pressure"

_PASCALS_PER_BAR = 100000.0


def amine_co2_partial_pressure(
    amine_type: str, T: Q, molarity: Q, co2_loading: float
) -> AmineCo2PartialPressureResult:
    """The equilibrium CO2 partial pressure over a loaded amine solution.

    Raises:
        InvalidInputError: on an unknown amine, a non-finite input, or a speciation
            that leaves the finite range.
        OutOfRangeError: on a non-positive temperature or molarity, or a negative
            loading, which the class itself throws on.
    """
    kind = solubility_amine(amine_type)
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "molarity": input_to_si(spec, "molarity", molarity),
        "co2_loading": co2_loading,
    }
    apply_checks(checks.on_input, values.get, warnings)

    if not all(math.isfinite(value) for value in values.values()):
        raise InvalidInputError(
            "co2_loading", "the class requires finite temperature, molarity and loading"
        )

    pressure = co2_partial_pressure(kind, values["T"], values["molarity"], values["co2_loading"])
    if not math.isfinite(pressure) or pressure < 0.0:
        raise InvalidInputError(
            "co2_loading",
            "the class's speciation produced a non-finite or negative partial pressure",
        )

    return AmineCo2PartialPressureResult(
        partial_pressure=from_si(pressure * _PASCALS_PER_BAR, "bar"),
        warnings=tuple(warnings),
    )
