"""``characterization.refinery_linear_blend_optimizer`` - the minimum-cost refinery blend.

Spec: ``specs/models/characterization/refinery_linear_blend_optimizer.toml``. Oracle:
``validation/neqsim/captures/refinery_linear_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_linear_blend_optimizer.rs`` line for line.
"""

from __future__ import annotations

import math
from collections.abc import Iterator, Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    api_gravity,
    blend_specific_gravity,
    require_mass_fraction,
    require_non_negative,
    require_positive,
    scalar_si,
    validate_binary_bounds,
    viscosity_blending_number,
)
from azoth.characterization.reference._refinery import (
    kinematic_viscosity as viscosity_from_number,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryLinearBlendOptimizerResult
from azoth.core.units import from_si, input_records_to_si, input_to_si

MODEL_ID = "characterization.refinery_linear_blend_optimizer"

FRACTION_TOLERANCE = 1.0e-9
PROPERTY_TOLERANCE = 1.0e-9
OBJECTIVE_TOLERANCE = 1.0e-12
MAXIMUM_SOURCES = 12


def _solve(matrix: Sequence[Sequence[float]], rhs: Sequence[float]) -> list[float] | None:
    """Gaussian elimination with partial pivoting; ``None`` when singular."""
    n = len(rhs)
    a = [[*matrix[row], rhs[row]] for row in range(n)]
    for column in range(n):
        pivot = max(range(column, n), key=lambda row: abs(a[row][column]))
        if abs(a[pivot][column]) < 1.0e-14:
            return None
        a[column], a[pivot] = a[pivot], a[column]
        for row in range(column + 1, n):
            factor = a[row][column] / a[column][column]
            for k in range(column, n + 1):
                a[row][k] -= factor * a[column][k]
    answer = [0.0] * n
    for row in range(n - 1, -1, -1):
        total = a[row][n]
        for k in range(row + 1, n):
            total -= a[row][k] * answer[k]
        answer[row] = total / a[row][row]
    return answer


def _satisfies(row: tuple[list[float], float, str], point: Sequence[float]) -> bool:
    coefficients, rhs, relation = row
    total = sum(
        coefficient * weight for coefficient, weight in zip(coefficients, point, strict=True)
    )
    tolerance = PROPERTY_TOLERANCE * max(1.0, abs(rhs))
    if relation == "eq":
        return abs(total - rhs) <= tolerance
    if relation == "geq":
        return total >= rhs - tolerance
    return total <= rhs + tolerance


def _vertex(
    rows: Sequence[tuple[list[float], float, str]], active: Sequence[int], n: int
) -> list[float] | None:
    matrix = [rows[index][0] for index in active]
    rhs = [rows[index][1] for index in active]
    point = _solve(matrix, rhs)
    if point is None:
        return None
    total = 0.0
    for index, weight in enumerate(point):
        if not math.isfinite(weight) or weight < -1.0e-12:
            return None
        point[index] = max(0.0, weight)
        total += point[index]
    if not math.isfinite(total) or abs(total - 1.0) > FRACTION_TOLERANCE:
        return None
    for index in range(n):
        point[index] /= total
    if any(not _satisfies(row, point) for row in rows):
        return None
    return point


def _objective(costs: Sequence[float], point: Sequence[float]) -> float:
    return sum(cost * weight for cost, weight in zip(costs, point, strict=True))


def _same_point(one: Sequence[float], other: Sequence[float]) -> bool:
    return all(abs(a - b) <= PROPERTY_TOLERANCE for a, b in zip(one, other, strict=True))


def _active_subsets(row_count: int, n: int) -> Iterator[list[int]]:
    """Every `n`-row subset in **bitmask order**, the order the Rust loop makes.

    `itertools.combinations` enumerates lexicographically by position, which is a
    different order: on a degenerate face the first optimal subset it reaches can be a
    different vertex from the first the port visits, and the two then disagree about the
    fractions of an optimum that is not unique. Both implementations must break the tie
    the same way.
    """
    for mask in range(1 << row_count):
        if mask.bit_count() != n:
            continue
        yield [bit for bit in range(row_count) if mask & (1 << bit)]


def refinery_linear_blend_optimizer(
    sources: Sequence[Mapping[str, Any]],
    temperature: Any,
    minimum_api_gravity: Any,
    maximum_api_gravity: Any,
    maximum_sulfur_mass_fraction: Any,
    maximum_nitrogen_mass_fraction: Any,
    minimum_kinematic_viscosity: Any,
    maximum_kinematic_viscosity: Any,
) -> RefineryLinearBlendOptimizerResult:
    """The minimum-cost refinery blend under quality constraints.

    Raises:
        InvalidInputError: for an invalid source or bound, a source count outside ``[2,12]``,
            no feasible blend, or a reconstructed recipe that misses a constraint.
    """
    spec = _models_gen.model(MODEL_ID)
    temperature_si = input_to_si(spec, "temperature", temperature)
    minimum_api = scalar_si(spec, "minimum_api_gravity", minimum_api_gravity)
    maximum_api = scalar_si(spec, "maximum_api_gravity", maximum_api_gravity)
    maximum_sulfur = scalar_si(spec, "maximum_sulfur_mass_fraction", maximum_sulfur_mass_fraction)
    maximum_nitrogen = scalar_si(
        spec, "maximum_nitrogen_mass_fraction", maximum_nitrogen_mass_fraction
    )
    minimum_viscosity = input_to_si(
        spec, "minimum_kinematic_viscosity", minimum_kinematic_viscosity
    )
    maximum_viscosity = input_to_si(
        spec, "maximum_kinematic_viscosity", maximum_kinematic_viscosity
    )

    rows_in: list[dict[str, Any]] = input_records_to_si(spec, "sources", sources)
    n = len(rows_in)
    if n < 2:
        raise InvalidInputError(
            "sources", "at least two complete refinery blend sources are required"
        )
    if n > MAXIMUM_SOURCES:
        raise InvalidInputError(
            "sources",
            f"at most {MAXIMUM_SOURCES} sources, an enumeration bound; {n} were supplied",
        )

    costs = [float(row["cost_per_mass"]) for row in rows_in]
    gravities = [float(row["specific_gravity"]) for row in rows_in]
    sulfur = [float(row["sulfur_mass_fraction"]) for row in rows_in]
    nitrogen = [float(row["nitrogen_mass_fraction"]) for row in rows_in]
    viscosities = [float(row["kinematic_viscosity"]) for row in rows_in]

    for index, cost in enumerate(costs):
        require_non_negative(cost, f"sources[{index}].cost_per_mass")
    for index, gravity in enumerate(gravities):
        require_positive(gravity, f"sources[{index}].specific_gravity")
    for index, value in enumerate(sulfur):
        require_mass_fraction(value, f"sources[{index}].sulfur_mass_fraction")
    for index, value in enumerate(nitrogen):
        require_mass_fraction(value, f"sources[{index}].nitrogen_mass_fraction")
    for index, viscosity in enumerate(viscosities):
        try:
            viscosity_blending_number(viscosity)
        except InvalidInputError as error:
            raise InvalidInputError(f"sources[{index}].kinematic_viscosity", str(error)) from error
    validate_binary_bounds(
        temperature_si,
        minimum_api,
        maximum_api,
        maximum_sulfur,
        maximum_nitrogen,
        minimum_viscosity,
        maximum_viscosity,
    )

    api = [api_gravity(gravity) for gravity in gravities]
    numbers = [viscosity_blending_number(viscosity) for viscosity in viscosities]
    minimum_number = viscosity_blending_number(minimum_viscosity)
    maximum_number = viscosity_blending_number(maximum_viscosity)

    rows: list[tuple[list[float], float, str]] = [
        ([1.0] * n, 1.0, "eq"),
        (api, minimum_api, "geq"),
        (api, maximum_api, "leq"),
        (sulfur, maximum_sulfur, "leq"),
        (nitrogen, maximum_nitrogen, "leq"),
        (numbers, minimum_number, "geq"),
        (numbers, maximum_number, "leq"),
    ]
    for index in range(n):
        unit = [0.0] * n
        unit[index] = 1.0
        rows.append((unit, 0.0, "geq"))

    best = math.inf
    best_point: list[float] | None = None
    for active in _active_subsets(len(rows), n):
        point = _vertex(rows, active, n)
        if point is None:
            continue
        value = _objective(costs, point)
        if value < best - OBJECTIVE_TOLERANCE:
            best = value
            best_point = point
    if best_point is None:
        raise InvalidInputError(
            "bounds", "no feasible refinery blend satisfies the quality constraints"
        )

    optimal: list[list[float]] = []
    for active in _active_subsets(len(rows), n):
        point = _vertex(rows, active, n)
        if point is None:
            continue
        value = _objective(costs, point)
        if abs(value - best) > OBJECTIVE_TOLERANCE * max(1.0, abs(best)):
            continue
        if not any(_same_point(other, point) for other in optimal):
            optimal.append(point)
    unique_optimum = len(optimal) == 1

    fractions = best_point
    specific_gravity = blend_specific_gravity(fractions, gravities)
    api_result = api_gravity(specific_gravity)
    sulfur_result = sum(w * s for w, s in zip(fractions, sulfur, strict=True))
    nitrogen_result = sum(w * n2 for w, n2 in zip(fractions, nitrogen, strict=True))
    require_mass_fraction(sulfur_result, "sulfur_mass_fraction")
    require_mass_fraction(nitrogen_result, "nitrogen_mass_fraction")
    blend_number = min(
        max(numbers),
        max(
            min(numbers),
            sum(w * number for w, number in zip(fractions, numbers, strict=True)),
        ),
    )
    viscosity = viscosity_from_number(blend_number)

    def within(value: float, lower: float, upper: float, name: str) -> None:
        tolerance = PROPERTY_TOLERANCE * max(1.0, abs(lower), abs(upper))
        if not math.isfinite(value) or value < lower - tolerance or value > upper + tolerance:
            raise InvalidInputError("bounds", f"the optimized {name} violates its constraint")

    def upper(value: float, bound: float, name: str) -> None:
        tolerance = PROPERTY_TOLERANCE * max(1.0, abs(bound))
        if not math.isfinite(value) or value < -tolerance or value > bound + tolerance:
            raise InvalidInputError("bounds", f"the optimized {name} violates its constraint")

    within(api_result, minimum_api, maximum_api, "API gravity")
    upper(sulfur_result, maximum_sulfur, "sulfur mass fraction")
    upper(nitrogen_result, maximum_nitrogen, "nitrogen mass fraction")
    within(viscosity, minimum_viscosity, maximum_viscosity, "kinematic viscosity")

    unit_cost = sum(w * c for w, c in zip(fractions, costs, strict=True))
    require_non_negative(unit_cost, "unit_cost_per_mass")

    def margin_lower(value: float, lower: float) -> float:
        margin = value - lower
        tolerance = PROPERTY_TOLERANCE * max(1.0, abs(value), abs(lower))
        if not math.isfinite(margin) or margin < -tolerance:
            return 0.0
        return max(0.0, margin)

    def margin_upper(value: float, upper: float) -> float:
        margin = upper - value
        tolerance = PROPERTY_TOLERANCE * max(1.0, abs(value), abs(upper))
        if not math.isfinite(margin) or margin < -tolerance:
            return 0.0
        return max(0.0, margin)

    def binding(margin: float, value: float, bound: float) -> bool:
        return margin <= PROPERTY_TOLERANCE * max(1.0, abs(value), abs(bound))

    api_lower = margin_lower(api_result, minimum_api)
    api_upper = margin_upper(api_result, maximum_api)
    sulfur_margin = margin_upper(sulfur_result, maximum_sulfur)
    nitrogen_margin = margin_upper(nitrogen_result, maximum_nitrogen)
    viscosity_lower = margin_lower(viscosity, minimum_viscosity)
    viscosity_upper = margin_upper(viscosity, maximum_viscosity)

    return RefineryLinearBlendOptimizerResult(
        source_mass_fraction=tuple(fractions),
        specific_gravity=specific_gravity,
        api_gravity=api_result,
        sulfur_mass_fraction=sulfur_result,
        nitrogen_mass_fraction=nitrogen_result,
        kinematic_viscosity=from_si(viscosity, "m**2/s"),
        unit_cost_per_mass=unit_cost,
        unique_optimum=unique_optimum,
        temperature=from_si(temperature_si, "K"),
        api_lower_margin=api_lower,
        api_upper_margin=api_upper,
        sulfur_margin=sulfur_margin,
        nitrogen_margin=nitrogen_margin,
        viscosity_lower_margin=from_si(viscosity_lower, "m**2/s"),
        viscosity_upper_margin=from_si(viscosity_upper, "m**2/s"),
        is_minimum_api_binding=binding(api_lower, api_result, minimum_api),
        is_maximum_api_binding=binding(api_upper, api_result, maximum_api),
        is_sulfur_binding=binding(sulfur_margin, sulfur_result, maximum_sulfur),
        is_nitrogen_binding=binding(nitrogen_margin, nitrogen_result, maximum_nitrogen),
        is_minimum_viscosity_binding=binding(viscosity_lower, viscosity, minimum_viscosity),
        is_maximum_viscosity_binding=binding(viscosity_upper, viscosity, maximum_viscosity),
        warnings=(),
    )
