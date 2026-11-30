"""``characterization.refinery_viscosity_binary_target`` - the unique binary blend for a target.

Spec: ``specs/models/characterization/refinery_viscosity_binary_target.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_viscosity_binary_target.rs`` line for line.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    kinematic_viscosity,
    viscosity_blending_number,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryViscosityBinaryTargetResult
from azoth.core.units import from_si, input_to_si

MODEL_ID = "characterization.refinery_viscosity_binary_target"


def refinery_viscosity_binary_target(
    first_kinematic_viscosity: Any,
    second_kinematic_viscosity: Any,
    target_kinematic_viscosity: Any,
    temperature: Any,
) -> RefineryViscosityBinaryTargetResult:
    """The unique binary mass blend that reaches a target viscosity.

    Raises:
        InvalidInputError: for a non-finite temperature, a viscosity outside the Refutas domain,
            equal source numbers, a target outside the closed source interval, or a computed
            fraction outside ``[0,1]``.
    """
    spec = _models_gen.model(MODEL_ID)
    temperature_si = input_to_si(spec, "temperature", temperature)
    if not math.isfinite(temperature_si):
        raise InvalidInputError("temperature", "the common viscosity temperature must be finite")
    first = input_to_si(spec, "first_kinematic_viscosity", first_kinematic_viscosity)
    second = input_to_si(spec, "second_kinematic_viscosity", second_kinematic_viscosity)
    target = input_to_si(spec, "target_kinematic_viscosity", target_kinematic_viscosity)

    first_number = viscosity_blending_number(first)
    second_number = viscosity_blending_number(second)
    target_number = viscosity_blending_number(target)
    if first_number == second_number:
        raise InvalidInputError(
            "first_kinematic_viscosity",
            "distinct source viscosities are required for a unique binary blend ratio",
        )
    minimum = min(first_number, second_number)
    maximum = max(first_number, second_number)
    if target_number < minimum or target_number > maximum:
        raise InvalidInputError(
            "target_kinematic_viscosity",
            "the target viscosity must be bounded by the two source viscosities",
        )

    first_fraction = (target_number - second_number) / (first_number - second_number)
    if not math.isfinite(first_fraction) or not 0.0 <= first_fraction <= 1.0:
        raise InvalidInputError(
            "first_source_mass_fraction",
            "the calculated binary blend mass fraction must be finite and bounded",
        )
    first_fraction = min(1.0, max(0.0, first_fraction))
    second_fraction = 1.0 - first_fraction

    blend_number = first_fraction * first_number + second_fraction * second_number
    blend_number = max(minimum, min(maximum, blend_number))
    blend_viscosity = kinematic_viscosity(blend_number)

    return RefineryViscosityBinaryTargetResult(
        first_source_mass_fraction=first_fraction,
        second_source_mass_fraction=second_fraction,
        viscosity_blending_number=blend_number,
        kinematic_viscosity=from_si(blend_viscosity, "m**2/s"),
        warnings=(),
    )
