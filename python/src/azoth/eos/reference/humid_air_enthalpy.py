"""``eos.humid_air_enthalpy`` - humid-air specific enthalpy on a dry-air basis.

Spec: ``specs/calcs/eos/humid_air_enthalpy.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirEnthalpyResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.humid_air_enthalpy"


def humid_air_enthalpy(T: Q, humidity_ratio: float) -> HumidAirEnthalpyResult:
    """The specific enthalpy, J/kg of dry air.

    Raises:
        OutOfRangeError: on a non-finite temperature or a negative humidity ratio.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "humidity_ratio": humidity_ratio,
    }
    apply_checks(checks.on_input, values.get, warnings)
    if not math.isfinite(values["T"]):
        raise OutOfRangeError("T", values["T"], "a non-finite temperature is not a state")

    t_celsius = values["T"] - 273.15
    kilojoules = 1.006 * t_celsius + humidity_ratio * (2501.0 + 1.86 * t_celsius)
    return HumidAirEnthalpyResult(
        enthalpy=from_si(1000.0 * kilojoules, "J/kg"),
        warnings=tuple(warnings),
    )
