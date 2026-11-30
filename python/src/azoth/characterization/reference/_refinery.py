"""The refinery blend screening rules shared by the six ``Refinery*`` mirrors.

Mirrors ``crates/azoth-characterization/src/refinery.rs``. NeqSim's classes are immutable
computations over primitive arrays; the validation, the Refutas pair, the ideal-additive-volume
gravity and the binary interval intersection are used by more than one class, so they live here
once rather than being restated in six mirrors.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any, cast

from azoth.core.errors import InvalidInputError
from azoth.core.units import input_to_si, input_to_si_shaped

#: ``RefineryAssayBlend.WATER_DENSITY_60F_KG_M3``, also the batch's.
WATER_DENSITY_60F_KG_M3 = 999.016

#: ``RefineryViscosityBlend.MINIMUM_KINEMATIC_VISCOSITY_CST``.
MINIMUM_KINEMATIC_VISCOSITY_CST = 0.2

REFUTAS_SCALE = 14.534
REFUTAS_OFFSET = 10.975
REFUTAS_VISCOSITY_OFFSET_CST = 0.8
CST_PER_SI = 1.0e6

#: ``RefineryBlendBatch.FRACTION_CLOSURE_TOLERANCE`` and the ledger's.
FRACTION_CLOSURE_TOLERANCE = 1.0e-12

#: ``RefineryBinaryBlendEnvelope.FRACTION_ROUNDOFF_TOLERANCE``.
FRACTION_ROUNDOFF_TOLERANCE = 1.0e-14


def vector_si(spec: Mapping[str, Any], field: str, values: Sequence[Any]) -> list[float]:
    """One declared vector input, in SI.

    A dimensionless vector crosses as bare numbers - the same rule `_scalar` uses on the
    test side and the transport uses for a `Vec<f64>` - while a dimensioned one requires
    quantities and converts them through the spec's own unit.
    """
    declaration = spec["inputs"][field]
    if declaration.get("unit", "dimensionless") == "dimensionless":
        return [float(value) for value in values]
    converted = cast(list[Any], input_to_si_shaped(spec, field, values))
    return [float(value) for value in converted]


def scalar_si(spec: Mapping[str, Any], field: str, value: Any) -> float:
    """One declared scalar input, in SI. Dimensionless crosses as a bare number."""
    declaration = spec["inputs"][field]
    if declaration.get("unit", "dimensionless") == "dimensionless":
        return float(value)
    return input_to_si(spec, field, value)


def require_non_negative(value: float, field: str) -> None:
    """A finite, non-negative value."""
    if not math.isfinite(value) or value < 0.0:
        raise InvalidInputError(field, f"{value} must be finite and non-negative")


def require_positive(value: float, field: str) -> None:
    """A finite, strictly positive value."""
    if not math.isfinite(value) or not value > 0.0:
        raise InvalidInputError(field, f"{value} must be finite and positive")


def require_mass_fraction(value: float, field: str) -> None:
    """A finite value in the closed unit interval."""
    if not math.isfinite(value) or not 0.0 <= value <= 1.0:
        raise InvalidInputError(field, f"{value} must be finite and between 0 and 1")


def normalised_masses(masses: Sequence[float]) -> tuple[float, list[float]]:
    """The sources' total mass and their normalised mass fractions."""
    if not masses:
        raise InvalidInputError("sources", "a blend of no sources has no mass")
    total = 0.0
    for index, mass in enumerate(masses):
        require_non_negative(mass, f"sources[{index}].mass")
        total += mass
        if not math.isfinite(total):
            raise InvalidInputError("sources", "the total source mass is not finite")
    if not total > 0.0:
        raise InvalidInputError("sources", "the blend must contain positive source mass")
    return total, [mass / total for mass in masses]


def viscosity_blending_number(viscosity_si: float) -> float:
    """``RefineryViscosityBlend.calculateViscosityBlendingNumber``, taking SI."""
    cst = viscosity_si * CST_PER_SI
    if not math.isfinite(viscosity_si) or not cst > MINIMUM_KINEMATIC_VISCOSITY_CST:
        raise InvalidInputError(
            "kinematic_viscosity",
            "kinematic viscosity must be finite and greater than 0.2 cSt",
        )
    number = REFUTAS_SCALE * math.log(math.log(cst + REFUTAS_VISCOSITY_OFFSET_CST)) + REFUTAS_OFFSET
    if not math.isfinite(number):
        raise InvalidInputError(
            "kinematic_viscosity", "the viscosity blending number must be finite"
        )
    return number


def kinematic_viscosity(number: float) -> float:
    """``RefineryViscosityBlend.calculateKinematicViscosityCSt``'s inverse, returning SI."""
    if not math.isfinite(number):
        raise InvalidInputError(
            "viscosity_blending_number", "the viscosity blending number must be finite"
        )
    cst = (
        math.exp(math.exp((number - REFUTAS_OFFSET) / REFUTAS_SCALE)) - REFUTAS_VISCOSITY_OFFSET_CST
    )
    if not math.isfinite(cst) or not cst > MINIMUM_KINEMATIC_VISCOSITY_CST:
        raise InvalidInputError(
            "kinematic_viscosity",
            "the calculated kinematic viscosity must be finite and greater than 0.2 cSt",
        )
    return cst / CST_PER_SI


def blend_specific_gravity(weights: Sequence[float], gravities: Sequence[float | None]) -> float:
    """``RefineryAssayBlend``'s ideal-additive-volume blend gravity."""
    additive_volume = 0.0
    for index, (weight, gravity) in enumerate(zip(weights, gravities, strict=True)):
        if not weight > 0.0:
            continue
        if gravity is None:
            raise InvalidInputError(
                f"sources[{index}].specific_gravity",
                "a positive-contribution source needs its specific gravity",
            )
        require_positive(gravity, f"sources[{index}].specific_gravity")
        additive_volume += weight / gravity
    gravity = 1.0 / additive_volume
    require_positive(gravity, "specific_gravity")
    return gravity


def api_gravity(specific_gravity: float) -> float:
    """``RefineryAssayBlend.getApiGravity``, unclamped."""
    return 141.5 / specific_gravity - 131.5


def validate_binary_sources(
    gravities: Sequence[float],
    sulfur: Sequence[float],
    nitrogen: Sequence[float],
    viscosities: Sequence[float],
) -> None:
    """The envelope and plan's two-source input domain."""
    for name, values in (
        ("specific_gravity", gravities),
        ("sulfur_mass_fraction", sulfur),
        ("nitrogen_mass_fraction", nitrogen),
        ("kinematic_viscosity", viscosities),
    ):
        if len(values) != 2:
            raise InvalidInputError(
                name, f"exactly two source {name} values are required, got {len(values)}"
            )
    for index, gravity in enumerate(gravities):
        require_positive(gravity, f"specific_gravity[{index}]")
    for index, value in enumerate(sulfur):
        require_mass_fraction(value, f"sulfur_mass_fraction[{index}]")
    for index, value in enumerate(nitrogen):
        require_mass_fraction(value, f"nitrogen_mass_fraction[{index}]")
    for viscosity in viscosities:
        viscosity_blending_number(viscosity)


def validate_binary_bounds(
    temperature: float,
    minimum_api: float,
    maximum_api: float,
    maximum_sulfur: float,
    maximum_nitrogen: float,
    minimum_viscosity: float,
    maximum_viscosity: float,
) -> None:
    """The envelope's quality bounds."""
    if not math.isfinite(temperature):
        raise InvalidInputError("temperature", "the common viscosity temperature must be finite")
    if (
        not math.isfinite(minimum_api)
        or not math.isfinite(maximum_api)
        or maximum_api < minimum_api
    ):
        raise InvalidInputError("api_gravity", "API-gravity bounds must be finite and ordered")
    require_mass_fraction(maximum_sulfur, "maximum_sulfur_mass_fraction")
    require_mass_fraction(maximum_nitrogen, "maximum_nitrogen_mass_fraction")
    if (
        not math.isfinite(minimum_viscosity)
        or not math.isfinite(maximum_viscosity)
        or not minimum_viscosity > MINIMUM_KINEMATIC_VISCOSITY_CST / CST_PER_SI
        or maximum_viscosity < minimum_viscosity
    ):
        raise InvalidInputError(
            "kinematic_viscosity",
            "kinematic-viscosity bounds must be finite, ordered, and greater than 0.2 cSt",
        )


def _intersect(
    interval: list[float],
    first_value: float,
    second_value: float,
    minimum_value: float,
    maximum_value: float,
    property_name: str,
) -> None:
    """``RefineryBinaryBlendEnvelope.intersectLinearConstraint``, in place."""
    slope = first_value - second_value
    if slope == 0.0:
        if first_value < minimum_value or first_value > maximum_value:
            raise _no_feasible(property_name)
        return
    first_intersection = (minimum_value - second_value) / slope
    second_intersection = (maximum_value - second_value) / slope
    property_minimum = min(first_intersection, second_intersection)
    property_maximum = max(first_intersection, second_intersection)
    updated_minimum = max(interval[0], property_minimum)
    updated_maximum = min(interval[1], property_maximum)
    if updated_minimum > updated_maximum:
        if updated_minimum - updated_maximum <= FRACTION_ROUNDOFF_TOLERANCE:
            shared = min(1.0, max(0.0, 0.5 * (updated_minimum + updated_maximum)))
            interval[0] = shared
            interval[1] = shared
            return
        raise _no_feasible(property_name)
    interval[0] = max(0.0, updated_minimum)
    interval[1] = min(1.0, updated_maximum)


def _no_feasible(property_name: str) -> InvalidInputError:
    return InvalidInputError(
        "bounds", f"no feasible binary blend satisfies the {property_name} constraint"
    )


def binary_envelope(
    gravities: Sequence[float],
    sulfur: Sequence[float],
    nitrogen: Sequence[float],
    viscosities: Sequence[float],
    temperature: float,
    minimum_api: float,
    maximum_api: float,
    maximum_sulfur: float,
    maximum_nitrogen: float,
    minimum_viscosity: float,
    maximum_viscosity: float,
) -> tuple[float, float]:
    """``RefineryBinaryBlendEnvelope``'s constructor: the four intersections."""
    validate_binary_sources(gravities, sulfur, nitrogen, viscosities)
    validate_binary_bounds(
        temperature,
        minimum_api,
        maximum_api,
        maximum_sulfur,
        maximum_nitrogen,
        minimum_viscosity,
        maximum_viscosity,
    )
    interval = [0.0, 1.0]
    _intersect(
        interval,
        api_gravity(gravities[0]),
        api_gravity(gravities[1]),
        minimum_api,
        maximum_api,
        "API-gravity",
    )
    _intersect(interval, sulfur[0], sulfur[1], 0.0, maximum_sulfur, "sulfur")
    _intersect(interval, nitrogen[0], nitrogen[1], 0.0, maximum_nitrogen, "nitrogen")
    first_number = viscosity_blending_number(viscosities[0])
    second_number = viscosity_blending_number(viscosities[1])
    minimum_number = viscosity_blending_number(minimum_viscosity)
    maximum_number = viscosity_blending_number(maximum_viscosity)
    _intersect(
        interval,
        first_number,
        second_number,
        minimum_number,
        maximum_number,
        "kinematic viscosity",
    )
    return interval[0], interval[1]
