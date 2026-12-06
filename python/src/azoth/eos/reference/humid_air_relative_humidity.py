"""``eos.humid_air_relative_humidity`` - relative humidity from humidity ratio.

Spec: ``specs/calcs/eos/humid_air_relative_humidity.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirRelativeHumidityResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._humid_air_saturation import EPSILON, saturation_pressure_water

CALC_ID = "eos.humid_air_relative_humidity"


def humid_air_relative_humidity(
    T: Q, P: Q, humidity_ratio: float
) -> HumidAirRelativeHumidityResult:
    """The relative humidity as a fraction.

    Raises:
        OutOfRangeError: outside ``(0, 647.096]`` K or where the saturation curve
            is not finite, on a non-positive pressure, or on a negative humidity
            ratio.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "humidity_ratio": humidity_ratio,
    }
    apply_checks(checks.on_input, values.get, warnings)

    p_sat = saturation_pressure_water(values["T"])
    if not math.isfinite(p_sat) or p_sat <= 0.0:
        raise OutOfRangeError(
            "T",
            values["T"],
            "the saturation curve is not a finite positive pressure at this temperature",
        )

    p_w = values["humidity_ratio"] * values["P"] / (EPSILON + values["humidity_ratio"])
    return HumidAirRelativeHumidityResult(
        relative_humidity=p_w / p_sat,
        warnings=tuple(warnings),
    )
