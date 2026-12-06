"""``eos.humid_air_saturated_heat_capacity`` - the saturated humid-air specific heat.

Spec: ``specs/calcs/eos/humid_air_saturated_heat_capacity.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HumidAirSaturatedHeatCapacityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

CALC_ID = "eos.humid_air_saturated_heat_capacity"


def humid_air_saturated_heat_capacity(
    T: Q,
) -> HumidAirSaturatedHeatCapacityResult:
    """The saturated humid-air specific heat capacity, J/(kg*K).

    Raises:
        OutOfRangeError: on a temperature at or below zero kelvin. Outside the
            fit's 250-300 K window the finite answer is returned with a warning.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    temperature = values["T"]
    kilojoules = (
        2.14627073e3
        - 3.28917768e1 * temperature
        + 1.89471075e-1 * temperature * temperature
        - 4.86290986e-4 * temperature * temperature * temperature
        + 4.69540143e-7 * temperature * temperature * temperature * temperature
    )
    return HumidAirSaturatedHeatCapacityResult(
        heat_capacity=from_si(1000.0 * kilojoules, "J/(kg*K)"),
        warnings=tuple(warnings),
    )
