"""``eos.humid_air_saturation_pressure`` - the water saturation pressure on the
humid-air path.

Spec: ``specs/calcs/eos/humid_air_saturation_pressure.toml``. The pure-Python
reference held to the Rust kernel by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirSaturationPressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._humid_air_saturation import saturation_pressure_water

CALC_ID = "eos.humid_air_saturation_pressure"


def humid_air_saturation_pressure(T: Q) -> HumidAirSaturationPressureResult:
    """The saturation pressure of water, Pa.

    Raises:
        OutOfRangeError: outside ``(0, 647.096]`` K, or where the branch is not a
            finite positive pressure.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    p_sat = saturation_pressure_water(values["T"])
    if not math.isfinite(p_sat) or p_sat <= 0.0:
        raise OutOfRangeError(
            "T",
            values["T"],
            "the saturation curve is not a finite positive pressure at this temperature",
        )

    return HumidAirSaturationPressureResult(
        p_sat=from_si(p_sat, "Pa"),
        warnings=tuple(warnings),
    )
