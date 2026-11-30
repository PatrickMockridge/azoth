"""``characterization.refinery_binary_blend_envelope`` - a binary blend's feasible interval.

Spec: ``specs/models/characterization/refinery_binary_blend_envelope.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_binary_blend_envelope.rs`` line for line.
"""

from __future__ import annotations

from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    binary_envelope,
    scalar_si,
    vector_si,
)
from azoth.core.result import RefineryBinaryBlendEnvelopeResult
from azoth.core.units import from_si, input_to_si

MODEL_ID = "characterization.refinery_binary_blend_envelope"


def refinery_binary_blend_envelope(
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
) -> RefineryBinaryBlendEnvelopeResult:
    """The feasible mass-fraction interval of a quality-constrained binary blend.

    Raises:
        InvalidInputError: if either source array is not exactly two entries, a source gravity is
            not positive, a quality is outside ``[0,1]``, a viscosity is outside the Refutas
            domain, a bound is not finite and ordered, or the constraints do not intersect.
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

    minimum, maximum = binary_envelope(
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
    return RefineryBinaryBlendEnvelopeResult(
        minimum_first_source_mass_fraction=minimum,
        maximum_first_source_mass_fraction=maximum,
        temperature=from_si(temperature_si, "K"),
        warnings=(),
    )
