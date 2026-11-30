"""``characterization.refinery_binary_blend_plan`` - a point or a minimum-cost endpoint.

Spec: ``specs/models/characterization/refinery_binary_blend_plan.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_binary_blend_plan.rs`` line for line.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    api_gravity,
    binary_envelope,
    blend_specific_gravity,
    require_mass_fraction,
    require_non_negative,
    scalar_si,
    vector_si,
    viscosity_blending_number,
)
from azoth.characterization.reference._refinery import (
    kinematic_viscosity as viscosity_from_number,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryBinaryBlendPlanResult
from azoth.core.units import from_si, input_to_si

MODEL_ID = "characterization.refinery_binary_blend_plan"


def refinery_binary_blend_plan(
    specific_gravity: Any,
    sulfur_mass_fraction: Any,
    nitrogen_mass_fraction: Any,
    kinematic_viscosity: Any,
    temperature: Any,
    minimum_api_gravity: Any,
    maximum_api_gravity: Any,
    maximum_sulfur_mass_fraction: Any,
    maximum_nitrogen_mass_fraction: Any,
    minimum_kinematic_viscosity: Any,
    maximum_kinematic_viscosity: Any,
    first_source_mass_fraction: Any = None,
    first_source_cost_per_mass: Any = None,
    second_source_cost_per_mass: Any = None,
) -> RefineryBinaryBlendPlanResult:
    """A point or a minimum-cost endpoint of a binary blend envelope.

    Raises:
        InvalidInputError: for the envelope's refusals, for stating both or neither of a point
            and its costs, for a point outside the interval, for a cost that is not finite and
            non-negative, or for equal costs over a non-degenerate interval.
    """
    spec = _models_gen.model(MODEL_ID)
    gravities = vector_si(spec, "specific_gravity", specific_gravity)
    sulfur = vector_si(spec, "sulfur_mass_fraction", sulfur_mass_fraction)
    nitrogen = vector_si(spec, "nitrogen_mass_fraction", nitrogen_mass_fraction)
    viscosities = vector_si(spec, "kinematic_viscosity", kinematic_viscosity)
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

    envelope_minimum, envelope_maximum = binary_envelope(
        gravities,
        sulfur,
        nitrogen,
        viscosities,
        temperature_si,
        minimum_api,
        maximum_api,
        maximum_sulfur,
        maximum_nitrogen,
        minimum_viscosity,
        maximum_viscosity,
    )

    cost: float | None
    if first_source_mass_fraction is not None:
        if first_source_cost_per_mass is not None or second_source_cost_per_mass is not None:
            raise InvalidInputError(
                "first_source_mass_fraction",
                "state a point with no costs, or both costs with no point",
            )
        point = scalar_si(spec, "first_source_mass_fraction", first_source_mass_fraction)
        if not math.isfinite(point) or point < envelope_minimum or point > envelope_maximum:
            raise InvalidInputError(
                "first_source_mass_fraction",
                "the first-source mass fraction must lie inside the feasible interval",
            )
        first = point
        cost = None
    else:
        if first_source_cost_per_mass is None or second_source_cost_per_mass is None:
            raise InvalidInputError(
                "first_source_mass_fraction",
                "state a point, or both source costs",
            )
        first_cost = scalar_si(spec, "first_source_cost_per_mass", first_source_cost_per_mass)
        second_cost = scalar_si(spec, "second_source_cost_per_mass", second_source_cost_per_mass)
        require_non_negative(first_cost, "first_source_cost_per_mass")
        require_non_negative(second_cost, "second_source_cost_per_mass")
        if first_cost < second_cost:
            first = envelope_maximum
        elif first_cost > second_cost or envelope_minimum == envelope_maximum:
            first = envelope_minimum
        else:
            raise InvalidInputError(
                "first_source_cost_per_mass",
                "equal source costs do not define a unique minimum-cost blend inside this envelope",
            )
        cost = first * first_cost + (1.0 - first) * second_cost
        require_non_negative(cost, "unit_cost_per_mass")

    second = 1.0 - first
    weights = (first, second)
    gravity = blend_specific_gravity(weights, gravities)
    api = api_gravity(gravity)
    blend_sulfur = weights[0] * sulfur[0] + weights[1] * sulfur[1]
    blend_nitrogen = weights[0] * nitrogen[0] + weights[1] * nitrogen[1]
    require_mass_fraction(blend_sulfur, "sulfur_mass_fraction")
    require_mass_fraction(blend_nitrogen, "nitrogen_mass_fraction")

    first_number = viscosity_blending_number(viscosities[0])
    second_number = viscosity_blending_number(viscosities[1])
    minimum_number = min(first_number, second_number)
    maximum_number = max(first_number, second_number)
    blend_number = min(
        maximum_number,
        max(minimum_number, weights[0] * first_number + weights[1] * second_number),
    )
    viscosity = viscosity_from_number(blend_number)

    return RefineryBinaryBlendPlanResult(
        first_source_mass_fraction=first,
        second_source_mass_fraction=second,
        specific_gravity=gravity,
        api_gravity=api,
        sulfur_mass_fraction=blend_sulfur,
        nitrogen_mass_fraction=blend_nitrogen,
        kinematic_viscosity=from_si(viscosity, "m**2/s"),
        has_unit_cost=cost is not None,
        unit_cost_per_mass=cost,
        warnings=(),
    )
