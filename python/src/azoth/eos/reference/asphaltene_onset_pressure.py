"""``eos.asphaltene_onset_pressure`` - where a solid asphaltene appears as pressure falls.

Spec: ``specs/models/eos/asphaltene_onset_pressure.toml``. The scan is NeqSim's
``AsphalteneOnsetPressureFlash``: a walk down from the start pressure, a solid-check flash
at every trial, a bisection on the first change in whether a precipitate is present, and
the class's optional lower-onset search below it. The solid is ``eos.tp_solid_flash``'s
``SolidFlash`` route. The class's pressure is bara; this mirror reproduces its arithmetic
there and converts once at the boundary.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AsphalteneOnsetPressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.asphaltene_solid import is_asphaltene
from azoth.eos.reference.tp_solid_flash import tp_solid_flash

MODEL_ID = "eos.asphaltene_onset_pressure"

#: The class's ``MAX_ITERATIONS``.
MAXIMUM_ITERATIONS = 100

#: The class's bisection cap, shared by the upper and lower searches.
BISECTION_LIMIT = 60

#: The class's default ``minPressure``, bara.
DEFAULT_MINIMUM_PRESSURE = 1.0

#: The class's default ``pressureStep``, bara.
DEFAULT_STEP = 5.0

#: The class's default ``pressureTolerance``, bara.
DEFAULT_TOLERANCE = 0.1

#: NeqSim's pressure unit, the class's own arithmetic's scale.
BARA = 1.0e5


def _solid_fraction(
    components: list[str],
    asphaltene: str,
    temperature: float,
    pressure_bara: float,
    z: list[float],
    eos: str,
) -> float:
    """The solid's share of the feed at a bara state."""
    return tp_solid_flash(
        components,
        asphaltene,
        from_si(temperature, "K"),
        from_si(pressure_bara * BARA, "Pa"),
        z,
        eos,
    ).solid_fraction


def _has_precipitate(
    components: list[str],
    asphaltene: str,
    temperature: float,
    pressure_bara: float,
    z: list[float],
    eos: str,
) -> bool:
    """Whether a state carries a material asphaltene precipitate."""
    return _solid_fraction(components, asphaltene, temperature, pressure_bara, z, eos) > 1.0e-10


def _bisect(
    present: Callable[[float], bool],
    stable_pressure: float,
    unstable_pressure: float,
    tolerance: float,
) -> float:
    """The class's ``refinePressure``: bisection on a bracket whose top is stable."""
    high = stable_pressure
    low = unstable_pressure
    iterations = 0
    while high - low > tolerance and iterations < BISECTION_LIMIT:
        iterations += 1
        middle = 0.5 * (high + low)
        if present(middle):
            low = middle
        else:
            high = middle
    if high - low > tolerance:
        raise SolverNotConvergedError(iterations, high - low, tolerance)
    return 0.5 * (high + low)


def _find_lower_onset(
    present: Callable[[float], bool],
    unstable_pressure: float,
    minimum: float,
    step: float,
    tolerance: float,
) -> float | None:
    """The class's ``searchLowerOnset``: the re-dissolution pressure, or None."""
    previous = unstable_pressure
    for _ in range(MAXIMUM_ITERATIONS):
        if previous <= minimum:
            break
        current = max(minimum, previous - step)
        if current == previous:
            break
        if not present(current):
            unstable = previous
            stable = current
            iterations = 0
            while unstable - stable > tolerance and iterations < BISECTION_LIMIT:
                iterations += 1
                middle = 0.5 * (unstable + stable)
                if present(middle):
                    unstable = middle
                else:
                    stable = middle
            return 0.5 * (unstable + stable)
        previous = current
    return None


def asphaltene_onset_pressure(
    components: Sequence[str],
    start_pressure: Q,
    temperature: Q,
    z: Sequence[float],
    min_pressure: Q | None = None,
    pressure_step: Q | None = None,
    pressure_tolerance: Q | None = None,
    search_lower_onset: bool | None = None,
    eos: str = "srk",
    asphaltene_component: str | None = None,
) -> AsphalteneOnsetPressureResult:
    """The onset pressure of a solid asphaltene.

    Raises:
        InvalidInputError: for a feed without exactly one asphaltene, an asphaltene with
            no inventory, a non-positive step or range, or a start below the minimum.
        SolverNotConvergedError: if the start is already precipitated, the scan exhausts
            its budget, or a bisection does not close.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "temperature", temperature)
    start_si = input_to_si(spec, "start_pressure", start_pressure)
    apply_checks(
        checks_for(spec).on_input,
        {"temperature": t, "start_pressure": start_si}.get,
        warnings,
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
            i for i, name in enumerate(names) if name.lower() == asphaltene_component.lower()
        ]
        if not matching:
            raise InvalidInputError(
                "asphaltene_component",
                f"`{asphaltene_component}` is not one of the feed's components",
            )
        index = matching[0]
    else:
        found = [i for i, name in enumerate(names) if is_asphaltene(name)]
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
        DEFAULT_MINIMUM_PRESSURE
        if min_pressure is None
        else input_to_si(spec, "min_pressure", min_pressure) / BARA
    )
    step = (
        DEFAULT_STEP
        if pressure_step is None
        else input_to_si(spec, "pressure_step", pressure_step) / BARA
    )
    tolerance = (
        DEFAULT_TOLERANCE
        if pressure_tolerance is None
        else input_to_si(spec, "pressure_tolerance", pressure_tolerance) / BARA
    )
    lower = True if search_lower_onset is None else bool(search_lower_onset)
    start = start_si / BARA

    if not (minimum > 0.0):
        raise InvalidInputError("min_pressure", "the minimum pressure must be positive")
    if not (step > 0.0):
        raise InvalidInputError("pressure_step", "the step must be finite and positive")
    if not (tolerance > 0.0):
        raise InvalidInputError("pressure_tolerance", "the tolerance must be finite and positive")
    if not (start > 0.0) or start < minimum:
        raise InvalidInputError(
            "start_pressure",
            f"the start {start} bara is not a positive pressure at or above "
            f"the minimum {minimum} bara",
        )

    def present(pressure_bara: float) -> bool:
        return _has_precipitate(names, asphaltene, t, pressure_bara, values, eos)

    start_fraction = _solid_fraction(names, asphaltene, t, start, values, eos)
    if start_fraction > 1.0e-10:
        raise SolverNotConvergedError(0, start_fraction, 1.0e-10)

    previous = start
    iteration = 0
    while previous > minimum:
        if iteration >= MAXIMUM_ITERATIONS:
            raise SolverNotConvergedError(iteration, previous - minimum, step)
        current = max(minimum, previous - step)
        if current == previous:
            raise InvalidInputError("pressure_step", "the step is too small to advance the search")
        if present(current):
            onset = _bisect(present, previous, current, tolerance)
            lower_onset = (
                _find_lower_onset(present, current, minimum, step, tolerance) if lower else None
            )
            state = max(minimum, onset - tolerance)
            solid = _solid_fraction(names, asphaltene, t, state, values, eos)
            fraction = min(1.0, solid / values[index]) if values[index] > 1.0e-20 else 0.0
            return AsphalteneOnsetPressureResult(
                onset_pressure=from_si(onset * BARA, "Pa"),
                lower_onset_pressure=(
                    None if lower_onset is None else from_si(lower_onset * BARA, "Pa")
                ),
                onset_found=True,
                precipitated_fraction=fraction,
                warnings=tuple(warnings),
            )
        previous = current
        iteration += 1

    return AsphalteneOnsetPressureResult(
        onset_pressure=None,
        lower_onset_pressure=None,
        onset_found=False,
        precipitated_fraction=0.0,
        warnings=tuple(warnings),
    )


__all__ = ["asphaltene_onset_pressure"]
