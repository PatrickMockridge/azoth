"""``eos.reservoir_mercury_saturation_temperature`` - the sulfide limit inversion.

Spec: ``specs/models/eos/reservoir_mercury_saturation_temperature.toml``. The sulfide limit
rises with temperature, so a mercury content inverts to the temperature at which the sulfide
has that limit. The search is ``ReservoirMercuryEstimator``'s: 60 bisection steps or 0.01 K,
each step a full EOS estimate at the fluid's pressure.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result_gen import ReservoirMercurySaturationTemperatureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._mineral_gas_solve import ReservoirFluid, fluid_mixture
from azoth.eos.reference.reservoir_mercury_estimator import (
    Settings,
    buffer_components,
    caller_measured,
    estimate,
    measurement_components,
    settings,
)

MODEL_ID = "eos.reservoir_mercury_saturation_temperature"

DEFAULT_LOW_TEMPERATURE = 293.15
DEFAULT_HIGH_TEMPERATURE = 523.15
BISECTION_TOLERANCE = 0.01
BISECTION_MAX_ITERATIONS = 60


def _sulfide_limit_at(
    measure_fluid: ReservoirFluid,
    buffer_fluid: ReservoirFluid,
    temperature: float,
    settings_row: Settings,
    measured: float | None,
) -> float:
    return estimate(
        measure_fluid.at_temperature(temperature),
        buffer_fluid.at_temperature(temperature),
        settings_row,
        measured,
    ).sulfide_limit


def reservoir_mercury_saturation_temperature(
    components: Sequence[str],
    eos: str,
    T: Q,
    P: Q,
    z: Sequence[float],
    mercury_mole_fraction: float,
    sulfide_phase: str | None = None,
    hydrogen_sulfide_basis: str | None = None,
    mercury_sulfide_activity: float | None = None,
    fe_carbonate_activity: float | None = None,
    water_activity: float | None = None,
    low_temperature: Q | None = None,
    high_temperature: Q | None = None,
) -> ReservoirMercurySaturationTemperatureResult:
    """The temperature at which a mercury content equals the sulfide limit.

    Args:
        components: the substances by name; the fluid must contain methane and CO2.
        eos: the fluid model the estimate uses.
        T: the present temperature; not used by the search.
        P: the reservoir pressure.
        z: overall mole fractions.
        mercury_mole_fraction: the content whose saturation temperature is sought.
        sulfide_phase: ``cinnabar`` or ``metacinnabar``; ``None`` is cinnabar.
        hydrogen_sulfide_basis: ``pyrite_siderite_buffer`` or ``fluid``; ``None`` is the
            buffer.
        mercury_sulfide_activity: the HgS activity; ``None`` is 1.
        fe_carbonate_activity: the FeCO3 activity; ``None`` is 0.38.
        water_activity: the water activity; ``None`` is 1.
        low_temperature: the lower bound; ``None`` takes 293.15 K.
        high_temperature: the upper bound; ``None`` takes 523.15 K.

    Returns:
        The temperature, or an absent temperature when the content lies outside the
        limits between the bounds.

    Raises:
        InvalidInputError: a non-positive mercury content, bounds that do not satisfy
            ``0 < low < high``, a fluid without methane or CO2, or an unknown enum.
        OutOfRangeError: a non-positive temperature or pressure, or an activity outside
            ``(0, 1]``.
    """
    spec = _models_gen.model(MODEL_ID)
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    content = float(mercury_mole_fraction)
    settings_row = settings(
        sulfide_phase,
        hydrogen_sulfide_basis,
        None if mercury_sulfide_activity is None else float(mercury_sulfide_activity),
        None if fe_carbonate_activity is None else float(fe_carbonate_activity),
        None if water_activity is None else float(water_activity),
    )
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
            "mercury_mole_fraction": content,
            "mercury_sulfide_activity": settings_row.mercury_sulfide_activity,
            "fe_carbonate_activity": settings_row.fe_carbonate_activity,
            "water_activity": settings_row.water_activity,
            "low_temperature": low,
            "high_temperature": high,
        }.get,
        warnings,
    )
    if not (low > 0.0 and high > low):
        raise InvalidInputError("low_temperature", "Temperature bounds must satisfy 0 < low < high")
    measured = caller_measured(components, z)
    measure_names, measure_z = measurement_components(components, z)
    buffer_names, buffer_z = buffer_components(components, z)
    measure_fluid = ReservoirFluid(
        measure_names, measure_z, fluid_mixture(eos, measure_names), t_si, p_si
    )
    buffer_fluid = ReservoirFluid(
        buffer_names, buffer_z, fluid_mixture(eos, buffer_names), t_si, p_si
    )

    target = math.log(content)
    f_low = (
        math.log(_sulfide_limit_at(measure_fluid, buffer_fluid, low, settings_row, measured))
        - target
    )
    f_high = (
        math.log(_sulfide_limit_at(measure_fluid, buffer_fluid, high, settings_row, measured))
        - target
    )
    if f_low > 0.0 or f_high < 0.0:
        return ReservoirMercurySaturationTemperatureResult(
            temperature=None, warnings=tuple(warnings)
        )
    lo = low
    hi = high
    iterations = 0
    while iterations < BISECTION_MAX_ITERATIONS and hi - lo > BISECTION_TOLERANCE:
        iterations += 1
        mid = 0.5 * (lo + hi)
        if (
            math.log(_sulfide_limit_at(measure_fluid, buffer_fluid, mid, settings_row, measured))
            - target
            < 0.0
        ):
            lo = mid
        else:
            hi = mid
    return ReservoirMercurySaturationTemperatureResult(
        temperature=from_si(0.5 * (lo + hi), "K"), warnings=tuple(warnings)
    )
