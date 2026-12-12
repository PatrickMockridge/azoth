"""``eos.reservoir_h2s_equilibration_temperature`` - the buffer's temperature inversion.

Spec: ``specs/models/eos/reservoir_h2s_equilibration_temperature.toml``. The buffered H2S
rises with temperature, so a measured H2S inverts to the temperature at which the
pyrite-siderite buffer had that H2S. The search is ``ReservoirH2SEstimator``'s: 60
bisection steps or 0.01 K, each step a full EOS buffer solution.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result_gen import ReservoirH2sEquilibrationTemperatureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._mineral_gas_solve import ReservoirFluid, fluid_mixture
from azoth.eos.reference.reservoir_h2s_estimator import (
    NCS_CALIBRATED_FE_CARBONATE_ACTIVITY,
    estimate,
    with_h2s,
)

MODEL_ID = "eos.reservoir_h2s_equilibration_temperature"

DEFAULT_LOW_TEMPERATURE = 293.15
DEFAULT_HIGH_TEMPERATURE = 523.15
BISECTION_TOLERANCE = 0.01
BISECTION_MAX_ITERATIONS = 60


def _buffered_ppm_at(
    fluid: ReservoirFluid,
    temperature: float,
    fe_carbonate_activity: float,
    water_activity: float,
) -> float:
    buffered, _warnings = estimate(
        fluid.at_temperature(temperature), fe_carbonate_activity, water_activity, False
    )
    return buffered.solve.ppm


def reservoir_h2s_equilibration_temperature(
    components: Sequence[str],
    eos: str,
    T: Q,
    P: Q,
    z: Sequence[float],
    measured_h2s_ppm: float,
    fe_carbonate_activity: float | None = None,
    water_activity: float | None = None,
    sulfate_minerals_present: bool | None = None,
    low_temperature: Q | None = None,
    high_temperature: Q | None = None,
) -> ReservoirH2sEquilibrationTemperatureResult:
    """The temperature at which the buffered H2S equals a measured H2S.

    Args:
        components: the substances by name; the fluid must contain methane and CO2.
        eos: the fluid model the buffer solution uses.
        T: the present temperature; not used by the search.
        P: the reservoir pressure.
        z: overall mole fractions.
        measured_h2s_ppm: the measured H2S, in mole ppm.
        fe_carbonate_activity: the FeCO3 activity; ``None`` takes 0.38.
        water_activity: the water activity; ``None`` takes 1.
        sulfate_minerals_present: accepted for the fluid state; it does not change the
            inversion.
        low_temperature: the lower bound; ``None`` takes 293.15 K.
        high_temperature: the upper bound; ``None`` takes 523.15 K.

    Returns:
        The equilibration temperature, or an absent temperature when the measured value
        lies outside the buffered range between the bounds.

    Raises:
        InvalidInputError: a non-positive measured H2S, bounds that do not satisfy
            ``0 < low < high``, a fluid without methane or CO2, or an unresolvable name.
        OutOfRangeError: a non-positive temperature or pressure, or an activity outside
            ``(0, 1]``.
    """
    _ = sulfate_minerals_present  # part of the fluid state; it does not change the inverse
    spec = _models_gen.model(MODEL_ID)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    measured = float(measured_h2s_ppm)
    fe = (
        NCS_CALIBRATED_FE_CARBONATE_ACTIVITY
        if fe_carbonate_activity is None
        else float(fe_carbonate_activity)
    )
    water = 1.0 if water_activity is None else float(water_activity)
    low = (
        DEFAULT_LOW_TEMPERATURE
        if low_temperature is None
        else float(input_to_si(spec, "low_temperature", low_temperature))
    )
    high = (
        DEFAULT_HIGH_TEMPERATURE
        if high_temperature is None
        else float(input_to_si(spec, "high_temperature", high_temperature))
    )
    checks = checks_for(spec)
    warnings: list[Warning] = []
    apply_checks(
        checks.on_input,
        {
            "T": t_si,
            "P": p_si,
            "measured_h2s_ppm": measured,
            "fe_carbonate_activity": fe,
            "water_activity": water,
            "low_temperature": low,
            "high_temperature": high,
        }.get,
        warnings,
    )
    if not (low > 0.0 and high > low):
        raise InvalidInputError("low_temperature", "Temperature bounds must satisfy 0 < low < high")
    names, composition = with_h2s(components, z)
    mixture = fluid_mixture(eos, names)
    fluid = ReservoirFluid(names, composition, mixture, t_si, p_si)
    if not fluid.has("methane") or not fluid.has("CO2"):
        raise InvalidInputError("components", "Fluid must contain methane and CO2")

    target = math.log(measured)
    f_low = math.log(_buffered_ppm_at(fluid, low, fe, water)) - target
    f_high = math.log(_buffered_ppm_at(fluid, high, fe, water)) - target
    if f_low > 0.0 or f_high < 0.0:
        return ReservoirH2sEquilibrationTemperatureResult(
            temperature=None, warnings=tuple(warnings)
        )
    lo = low
    hi = high
    iterations = 0
    while iterations < BISECTION_MAX_ITERATIONS and hi - lo > BISECTION_TOLERANCE:
        iterations += 1
        mid = 0.5 * (lo + hi)
        if math.log(_buffered_ppm_at(fluid, mid, fe, water)) - target < 0.0:
            lo = mid
        else:
            hi = mid
    return ReservoirH2sEquilibrationTemperatureResult(
        temperature=from_si(0.5 * (lo + hi), "K"), warnings=tuple(warnings)
    )
