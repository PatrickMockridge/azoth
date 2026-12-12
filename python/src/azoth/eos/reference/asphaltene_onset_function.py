"""``eos.asphaltene_onset_function`` - one onset at a temperature for a fitted parameter.

Spec: ``specs/models/eos/asphaltene_onset_function.toml``. NeqSim's
``AsphalteneOnsetFunction.calcValue``: the parameter is applied to the fluid and the onset
is searched from a fixed start, always finitely - the start pressure when it is already
precipitated, the minimum when no transition is bracketed. The two modes here are the cubic
arithmetic: ``binary_interaction``'s size-scaled ``kij`` and ``molar_mass``'s
mass-conserving re-characterisation.
"""

from __future__ import annotations

import dataclasses
import math
from collections.abc import Sequence

from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AsphalteneOnsetFunctionResult
from azoth.core.result_base import AsphalteneOnsetKind
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos import components as databank
from azoth.eos.mixture import Mixture
from azoth.eos.reference.asphaltene_solid import is_asphaltene, size_asymmetry_kij
from azoth.eos.reference.tp_solid_flash import _solid_flash_on

MODEL_ID = "eos.asphaltene_onset_function"

#: The class's ``MAX_ITERATIONS``.
MAXIMUM_ITERATIONS = 100

#: The class's bisection cap.
BISECTION_LIMIT = 60

#: The function's default ``startPressure``, bara.
DEFAULT_START_PRESSURE = 500.0

#: The function's default ``minPressure``, bara.
DEFAULT_MINIMUM_PRESSURE = 10.0

#: The function's default ``pressureStep``, bara.
DEFAULT_STEP = 10.0

#: The function's default ``pressureTolerance``, bara.
DEFAULT_TOLERANCE = 0.5

#: The Pedersen molar-mass clamp, g/mol.
MINIMUM_ASPHALTENE_MW = 500.0
MAXIMUM_ASPHALTENE_MW = 5000.0

#: Methane's default size, ``Tc/Pc`` in K/Pa.
DEFAULT_METHANE_SIZE = 190.564 / 4.599e6

#: NeqSim's pressure unit.
BARA = 1.0e5


def _size(component: object) -> float:
    """A component's ``Tc/Pc`` in base units."""
    tc = float(component.Tc.to_base_units().magnitude)  # type: ignore[attr-defined]
    pc = float(component.Pc.to_base_units().magnitude)  # type: ignore[attr-defined]
    return tc / pc


def _scaled_kij(mixture: Mixture, names: list[str], index: int, kij: float) -> Mixture:
    """The class's ``applyScaledKij``: every non-water pair by size asymmetry."""
    asph_size = _size(mixture.components[index])
    lower = [name.lower() for name in names]
    methane_size = (
        _size(mixture.components[lower.index("methane")])
        if "methane" in lower
        else DEFAULT_METHANE_SIZE
    )
    methane_shape = size_asymmetry_kij(asph_size, methane_size, 1.0)
    matrix = [list(row) for row in mixture.kij]
    for k in range(len(names)):
        if k == index or lower[k] == "water":
            continue
        value = (
            kij * size_asymmetry_kij(asph_size, _size(mixture.components[k]), 1.0) / methane_shape
            if methane_shape > 0.0
            else kij
        )
        matrix[index][k] = value
        matrix[k][index] = value
    return dataclasses.replace(mixture, kij=tuple(tuple(row) for row in matrix))


def _molar_mass_mixture(
    mixture: Mixture, z: list[float], index: int, molar_mass_kg: float
) -> tuple[Mixture, list[float]]:
    """The class's ``applyMolarMass``: mass conserved, the molar mass clamped."""
    clamped = (
        min(max(molar_mass_kg * 1000.0, MINIMUM_ASPHALTENE_MW), MAXIMUM_ASPHALTENE_MW) / 1000.0
    )
    old = mixture.components[index].molar_mass
    if old is None:
        raise InvalidInputError(
            "asphaltene_molar_mass",
            "the molar-mass mode needs the asphaltene's own molar mass",
        )
    old_mass = float(old.to_base_units().magnitude)
    new_moles = z[index] * old_mass / clamped
    total = 1.0 - z[index] + new_moles
    adjusted = [value / total for value in z]
    adjusted[index] = new_moles / total
    components = list(mixture.components)
    components[index] = dataclasses.replace(
        components[index], molar_mass=from_si(clamped, "kg/mol")
    )
    return dataclasses.replace(mixture, components=tuple(components)), adjusted


def _has_precipitate(
    mixture: Mixture,
    index: int,
    asphaltene: str,
    temperature: float,
    pressure_bara: float,
    z: list[float],
    eos: str,
) -> bool:
    """Whether a flash at the state carries a material precipitate."""
    result = _solid_flash_on(
        mixture,
        index,
        asphaltene,
        from_si(temperature, "K"),
        from_si(pressure_bara * BARA, "Pa"),
        temperature,
        pressure_bara * BARA,
        z,
        eos,
        [],
    )
    return result.solid_fraction > 1.0e-10


def _scan(
    mixture: Mixture,
    index: int,
    asphaltene: str,
    temperature: float,
    z: list[float],
    eos: str,
    start: float,
    minimum: float,
    step: float,
    tolerance: float,
) -> tuple[float, AsphalteneOnsetKind]:
    """The function's onset pressure in bara with its finite fallbacks."""

    def present(pressure_bara: float) -> bool:
        return _has_precipitate(mixture, index, asphaltene, temperature, pressure_bara, z, eos)

    if present(start):
        return start, AsphalteneOnsetKind.START_PRECIPITATED
    previous = start
    iteration = 0
    while previous > minimum:
        if iteration >= MAXIMUM_ITERATIONS:
            return start, AsphalteneOnsetKind.START_PRECIPITATED
        current = max(minimum, previous - step)
        if current == previous:
            raise InvalidInputError("pressure_step", "the step is too small to advance the search")
        if present(current):
            high = previous
            low = current
            bisections = 0
            while high - low > tolerance and bisections < BISECTION_LIMIT:
                bisections += 1
                middle = 0.5 * (high + low)
                if present(middle):
                    low = middle
                else:
                    high = middle
            if high - low > tolerance:
                return start, AsphalteneOnsetKind.START_PRECIPITATED
            return 0.5 * (high + low), AsphalteneOnsetKind.ONSET
        previous = current
        iteration += 1
    return minimum, AsphalteneOnsetKind.NO_ONSET


def asphaltene_onset_function(
    components: Sequence[str],
    temperature: Q,
    z: Sequence[float],
    eos: str = "srk",
    parameter_type: str = "binary_interaction",
    base_methane_kij: float | None = None,
    methane_kij: float | None = None,
    asphaltene_molar_mass: Q | None = None,
    start_pressure: Q | None = None,
    min_pressure: Q | None = None,
    pressure_step: Q | None = None,
    pressure_tolerance: Q | None = None,
    asphaltene_component: str | None = None,
) -> AsphalteneOnsetFunctionResult:
    """The onset pressure at a temperature for one fitted parameter.

    Raises:
        InvalidInputError: for a feed without exactly one asphaltene, an asphaltene with
            no inventory, a parameter type and parameter that disagree, or a non-positive
            search setting.
    """
    spec = _models_gen.model(MODEL_ID)
    warnings: list[Warning] = []
    t = input_to_si(spec, "temperature", temperature)
    apply_checks(checks_for(spec).on_input, {"temperature": t}.get, warnings)

    names = [str(name) for name in components]
    values = [float(value) for value in z]
    n = len(names)
    if len(values) != n:
        raise InvalidInputError("z", f"a feed for {n} components has {len(values)} entries")
    if any(value < 0.0 for value in values):
        raise InvalidInputError("z", "a mole fraction cannot be negative")
    total = sum(values)
    if not math.isfinite(total):
        raise InvalidInputError("z", "the mole fractions must be finite")
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError("z", "the mole fractions do not sum to one")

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

    if parameter_type == "binary_interaction" and asphaltene_molar_mass is not None:
        raise InvalidInputError(
            "asphaltene_molar_mass", "the binary-interaction mode does not read a molar mass"
        )
    if parameter_type == "molar_mass" and methane_kij is not None:
        raise InvalidInputError(
            "methane_kij", "the molar-mass mode does not read an interaction parameter"
        )

    start = (
        DEFAULT_START_PRESSURE
        if start_pressure is None
        else input_to_si(spec, "start_pressure", start_pressure) / BARA
    )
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
    if not (minimum > 0.0) or not (start >= minimum):
        raise InvalidInputError(
            "min_pressure", f"the range [{minimum}, {start}] bara is not positive"
        )
    if not (step > 0.0):
        raise InvalidInputError("pressure_step", "the step must be positive")
    if not (tolerance > 0.0):
        raise InvalidInputError("pressure_tolerance", "the tolerance must be positive")

    mixture, _ = databank.mixture_of(names, eos=eos)
    if base_methane_kij is not None:
        if not math.isfinite(base_methane_kij):
            raise InvalidInputError("base_methane_kij", "the interaction parameter must be finite")
        mixture = _scaled_kij(mixture, names, index, base_methane_kij)
    if parameter_type == "binary_interaction":
        if methane_kij is None:
            raise InvalidInputError(
                "methane_kij",
                "the binary-interaction mode needs the asphaltene-methane interaction parameter",
            )
        if not math.isfinite(methane_kij):
            raise InvalidInputError("methane_kij", "the interaction parameter must be finite")
        mixture = _scaled_kij(mixture, names, index, methane_kij)
        used = values
    elif parameter_type == "molar_mass":
        if asphaltene_molar_mass is None:
            raise InvalidInputError(
                "asphaltene_molar_mass", "the molar-mass mode needs the asphaltene's molar mass"
            )
        molar_mass = input_to_si(spec, "asphaltene_molar_mass", asphaltene_molar_mass)
        mixture, used = _molar_mass_mixture(mixture, values, index, molar_mass)
    else:
        raise InvalidInputError(
            "parameter_type", f"`{parameter_type}` is not `binary_interaction` or `molar_mass`"
        )

    onset, kind = _scan(mixture, index, asphaltene, t, used, eos, start, minimum, step, tolerance)
    return AsphalteneOnsetFunctionResult(
        onset_pressure=from_si(onset * BARA, "Pa"),
        kind=kind,
        warnings=tuple(warnings),
    )


__all__ = ["asphaltene_onset_function"]
