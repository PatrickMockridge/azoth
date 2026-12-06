"""``eos.humid_air_humidity_ratio`` - humidity ratio from relative humidity.

Spec: ``specs/calcs/eos/humid_air_humidity_ratio.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirHumidityRatioResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._humid_air_saturation import EPSILON, saturation_pressure_water

CALC_ID = "eos.humid_air_humidity_ratio"


def humid_air_humidity_ratio(T: Q, P: Q, relative_humidity: float) -> HumidAirHumidityRatioResult:
    """The humidity ratio, kg of water per kg of dry air.

    Raises:
        OutOfRangeError: outside ``(0, 647.096]`` K or where the saturation curve
            is not finite, on a non-positive pressure, or on a total pressure at
            or below the water partial pressure.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "relative_humidity": relative_humidity,
    }
    apply_checks(checks.on_input, values.get, warnings)

    p_sat = saturation_pressure_water(values["T"])
    if not math.isfinite(p_sat) or p_sat <= 0.0:
        raise OutOfRangeError(
            "T",
            values["T"],
            "the saturation curve is not a finite positive pressure at this temperature",
        )
    p_w = values["relative_humidity"] * p_sat
    if values["P"] <= p_w:
        raise OutOfRangeError(
            "P",
            values["P"],
            "the total pressure is at or below the water partial pressure, "
            "which is not a moist-air state",
        )

    return HumidAirHumidityRatioResult(
        humidity_ratio=EPSILON * p_w / (values["P"] - p_w),
        warnings=tuple(warnings),
    )
