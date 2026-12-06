"""``eos.humid_air_dew_point`` - the water dew point of moist air.

Spec: ``specs/calcs/eos/humid_air_dew_point.toml``. The class's fixed-step Newton
on the saturation-pressure curve.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirDewPointResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._humid_air_saturation import (
    CRITICAL_PRESSURE_PA,
    EPSILON,
    saturation_pressure_water,
)

CALC_ID = "eos.humid_air_dew_point"

START_TEMPERATURE_K = 273.15
DERIVATIVE_STEP_K = 0.01
RELATIVE_TOLERANCE = 1.0e-6
MAX_ITERATIONS = 50


def humid_air_dew_point(humidity_ratio: float, P: Q) -> HumidAirDewPointResult:
    """The water dew-point temperature, K.

    Raises:
        OutOfRangeError: on a non-positive humidity ratio or pressure, on a water
            partial pressure above the critical pressure, or on an iterate that
            leaves the saturation curve.
        SolverNotConvergedError: when the 50-step ceiling is reached.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "humidity_ratio": humidity_ratio,
        "P": input_to_si(spec, "P", P),
    }
    apply_checks(checks.on_input, values.get, warnings)

    p_w = values["humidity_ratio"] * values["P"] / (EPSILON + values["humidity_ratio"])
    if p_w > CRITICAL_PRESSURE_PA:
        raise OutOfRangeError(
            "humidity_ratio",
            humidity_ratio,
            "the water partial pressure is above the critical pressure, where no dew point exists",
        )

    temperature = START_TEMPERATURE_K
    residual = math.inf
    for _ in range(MAX_ITERATIONS):
        p_sat = saturation_pressure_water(temperature)
        if not math.isfinite(p_sat) or p_sat <= 0.0:
            raise OutOfRangeError(
                "humidity_ratio",
                humidity_ratio,
                "the iteration left the saturation curve, where this state has no dew point",
            )
        f = p_sat - p_w
        residual = abs(f / p_w)
        if residual < RELATIVE_TOLERANCE:
            return HumidAirDewPointResult(
                dew_point=from_si(temperature, "K"),
                warnings=tuple(warnings),
            )
        derivative = (
            saturation_pressure_water(temperature + DERIVATIVE_STEP_K)
            - saturation_pressure_water(temperature - DERIVATIVE_STEP_K)
        ) / (2.0 * DERIVATIVE_STEP_K)
        if derivative == 0.0:
            raise OutOfRangeError(
                "humidity_ratio",
                humidity_ratio,
                "the iteration left the saturation curve, where this state has no dew point",
            )
        temperature -= f / derivative

    raise SolverNotConvergedError(MAX_ITERATIONS, residual, RELATIVE_TOLERANCE)
