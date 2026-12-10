"""``eos.asphaltene_onset_temperature`` - where a solid asphaltene dissolves or appears.

Spec: ``specs/models/eos/asphaltene_onset_temperature.toml``. The scan is NeqSim's
``AsphalteneOnsetTemperatureFlash``: a walk from the start temperature in one direction,
a solid-check flash at every trial, and a bisection on the first change in whether a
precipitate is present. The solid is ``eos.tp_solid_flash``'s ``SolidFlash`` route.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AsphalteneOnsetTemperatureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.asphaltene_solid import is_asphaltene
from azoth.eos.reference.tp_solid_flash import tp_solid_flash

MODEL_ID = "eos.asphaltene_onset_temperature"

#: The class's ``MAX_ITERATIONS``.
MAXIMUM_ITERATIONS = 100

#: The class's bisection cap.
BISECTION_LIMIT = 60

#: The class's default ``minTemperature``, K.
DEFAULT_MINIMUM_TEMPERATURE = 273.15

#: The class's default ``maxTemperature``, K.
DEFAULT_MAXIMUM_TEMPERATURE = 473.15

#: The class's default ``temperatureStep``, K.
DEFAULT_STEP = 10.0

#: The class's default ``temperatureTolerance``, K.
DEFAULT_TOLERANCE = 0.5


def _has_precipitate(
    components: list[str],
    asphaltene: str,
    temperature: float,
    pressure: float,
    z: list[float],
    eos: str,
) -> bool:
    """Whether a solid-check flash reports a material asphaltene precipitate."""
    result = tp_solid_flash(
        components,
        asphaltene,
        from_si(temperature, "K"),
        from_si(pressure, "Pa"),
        z,
        eos,
    )
    return result.solid_fraction > 1.0e-10


def _bisect(
    present: Callable[[float], bool],
    stable_temperature: float,
    unstable_temperature: float,
    tolerance: float,
) -> float:
    """The class's ``refineTemperature``: bisection on a stable/unstable bracket."""
    stable = stable_temperature
    unstable = unstable_temperature
    iterations = 0
    while abs(stable - unstable) > tolerance and iterations < BISECTION_LIMIT:
        iterations += 1
        middle = 0.5 * (stable + unstable)
        if present(middle):
            unstable = middle
        else:
            stable = middle
    if abs(stable - unstable) > tolerance:
        raise SolverNotConvergedError(iterations, abs(stable - unstable), tolerance)
    return 0.5 * (stable + unstable)


def asphaltene_onset_temperature(
    components: Sequence[str],
    start_temperature: Q,
    pressure: Q,
    z: Sequence[float],
    min_temperature: Q | None = None,
    max_temperature: Q | None = None,
    temperature_step: Q | None = None,
    temperature_tolerance: Q | None = None,
    search_decreasing: bool | None = None,
    eos: str = "srk",
    asphaltene_component: str | None = None,
) -> AsphalteneOnsetTemperatureResult:
    """The onset temperature of a solid asphaltene.

    Raises:
        InvalidInputError: if ``z`` is the wrong length or does not sum to one; if the
            feed names no single asphaltene or the named one carries no inventory; if a
            search bound or step is not positive; or if the start lies outside the range.
        SolverNotConvergedError: if the search exhausts its step budget or its bisection.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t_start = input_to_si(spec, "start_temperature", start_temperature)
    p_si = input_to_si(spec, "pressure", pressure)
    apply_checks(
        checks_for(spec).on_input, {"pressure": p_si, "start_temperature": t_start}.get, warnings
    )

    names = [str(name) for name in components]
    values = [float(value) for value in z]
    n = len(names)
    if len(values) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(values)} entries")
    if any(value < 0.0 for value in values):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(values)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "z",
            f"the mole fractions sum to {total}, not to one; they are checked, not renormalised",
        )

    if asphaltene_component is not None:
        matching = [
            index
            for index, name in enumerate(names)
            if name.lower() == asphaltene_component.lower()
        ]
        if not matching:
            raise InvalidInputError(
                "asphaltene_component",
                f"`{asphaltene_component}` is not one of the feed's components",
            )
        index = matching[0]
    else:
        found = [index for index, name in enumerate(names) if is_asphaltene(name)]
        if len(found) != 1:
            raise InvalidInputError(
                "asphaltene_component",
                f"the feed names {len(found)} asphaltene components, and exactly one is required",
            )
        index = found[0]
    if values[index] <= 0.0:
        raise InvalidInputError(
            "asphaltene_component",
            "the asphaltene carries no inventory, and an onset needs a precipitate to find",
        )
    asphaltene = names[index]

    minimum = (
        DEFAULT_MINIMUM_TEMPERATURE
        if min_temperature is None
        else input_to_si(spec, "min_temperature", min_temperature)
    )
    maximum = (
        DEFAULT_MAXIMUM_TEMPERATURE
        if max_temperature is None
        else input_to_si(spec, "max_temperature", max_temperature)
    )
    step = (
        DEFAULT_STEP
        if temperature_step is None
        else input_to_si(spec, "temperature_step", temperature_step)
    )
    tolerance = (
        DEFAULT_TOLERANCE
        if temperature_tolerance is None
        else input_to_si(spec, "temperature_tolerance", temperature_tolerance)
    )
    decreasing = True if search_decreasing is None else bool(search_decreasing)

    if not (minimum > 0.0) or not (maximum > minimum):
        raise InvalidInputError(
            "min_temperature", f"the range [{minimum}, {maximum}] K is not a positive interval"
        )
    if not (step > 0.0):
        raise InvalidInputError("temperature_step", "the step must be finite and positive")
    if not (tolerance > 0.0):
        raise InvalidInputError(
            "temperature_tolerance", "the tolerance must be finite and positive"
        )
    if t_start < minimum or t_start > maximum:
        raise InvalidInputError(
            "start_temperature",
            f"the start {t_start} K lies outside the range [{minimum}, {maximum}] K",
        )

    def present(temperature: float) -> bool:
        return _has_precipitate(names, asphaltene, temperature, p_si, values, eos)

    limit = minimum if decreasing else maximum
    direction = -1.0 if decreasing else 1.0
    previous = t_start
    previously_precipitated = present(previous)
    iteration = 0
    while previous != limit:
        if iteration >= MAXIMUM_ITERATIONS:
            raise SolverNotConvergedError(iteration, abs(previous - limit), step)
        trial = previous + direction * step
        current = max(trial, limit) if decreasing else min(trial, limit)
        if current == previous:
            raise InvalidInputError(
                "temperature_step", "the step is too small to advance the search"
            )
        precipitated = present(current)
        if precipitated != previously_precipitated:
            stable, unstable = (previous, current) if precipitated else (current, previous)
            onset = _bisect(present, stable, unstable, tolerance)
            return AsphalteneOnsetTemperatureResult(
                onset_temperature=from_si(onset, "K"),
                onset_found=True,
                warnings=tuple(warnings),
            )
        previously_precipitated = precipitated
        previous = current
        iteration += 1

    return AsphalteneOnsetTemperatureResult(
        onset_temperature=None, onset_found=False, warnings=tuple(warnings)
    )


__all__ = ["asphaltene_onset_temperature"]
