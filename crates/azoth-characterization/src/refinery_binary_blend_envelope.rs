//! `characterization.refinery_binary_blend_envelope` - a binary blend's feasible interval.
//!
//! Spec: `specs/models/characterization/refinery_binary_blend_envelope.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! The interval is the intersection of four affine constraints on the first source's mass
//! fraction: API gravity (linear in reciprocal specific gravity), sulfur, nitrogen and the
//! Refutas number. The constructor's `[0,1]` start and its `1e-14` collapse are the class's own.

use azoth_core::Result;
use azoth_core::units::{DiffusionCoefficient, ThermodynamicTemperature};

use crate::refinery::binary_envelope;
use crate::results::RefineryBinaryBlendEnvelopeResult;

/// The feasible mass-fraction interval of a quality-constrained binary blend.
///
/// # Errors
/// `InvalidInput` if either source array is not exactly two entries, a source gravity is not
/// positive, a quality is outside `[0,1]`, a viscosity is outside the Refutas domain, a bound
/// is not finite and ordered, or the constraints have no intersection.
#[allow(clippy::too_many_arguments)]
pub fn refinery_binary_blend_envelope(
    specific_gravity: &[f64],
    sulfur_mass_fraction: &[f64],
    nitrogen_mass_fraction: &[f64],
    kinematic_viscosity: &[DiffusionCoefficient],
    temperature: ThermodynamicTemperature,
    minimum_api_gravity: f64,
    maximum_api_gravity: f64,
    maximum_sulfur_mass_fraction: f64,
    maximum_nitrogen_mass_fraction: f64,
    minimum_kinematic_viscosity: DiffusionCoefficient,
    maximum_kinematic_viscosity: DiffusionCoefficient,
) -> Result<RefineryBinaryBlendEnvelopeResult> {
    let envelope = binary_envelope(
        specific_gravity,
        sulfur_mass_fraction,
        nitrogen_mass_fraction,
        kinematic_viscosity,
        temperature,
        minimum_api_gravity,
        maximum_api_gravity,
        maximum_sulfur_mass_fraction,
        maximum_nitrogen_mass_fraction,
        minimum_kinematic_viscosity,
        maximum_kinematic_viscosity,
    )?;
    Ok(RefineryBinaryBlendEnvelopeResult {
        minimum_first_source_mass_fraction: envelope.minimum,
        maximum_first_source_mass_fraction: envelope.maximum,
        temperature,
        warnings: Vec::new(),
    })
}
