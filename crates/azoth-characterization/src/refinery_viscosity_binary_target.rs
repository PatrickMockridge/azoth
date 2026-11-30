//! `characterization.refinery_viscosity_binary_target` - the unique binary blend for a target.
//!
//! Spec: `specs/models/characterization/refinery_viscosity_binary_target.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! The target is exact in the Refutas number, not in viscosity:
//! `w1 = (Nt - N2) / (N1 - N2)`. Equal source numbers have no unique ratio and a target outside
//! the closed source interval has no non-negative blend.

use azoth_core::units::{DiffusionCoefficient, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::refinery::{kinematic_viscosity, viscosity_blending_number};
use crate::results::RefineryViscosityBinaryTargetResult;

/// The unique binary mass blend that reaches a target viscosity.
///
/// # Errors
/// `InvalidInput` if the temperature is not finite, a viscosity is outside the Refutas domain,
/// the sources have equal blending numbers, the target lies outside the source interval, or
/// the computed fraction is not finite and inside `[0,1]`.
pub fn refinery_viscosity_binary_target(
    first_kinematic_viscosity: DiffusionCoefficient,
    second_kinematic_viscosity: DiffusionCoefficient,
    target_kinematic_viscosity: DiffusionCoefficient,
    temperature: ThermodynamicTemperature,
) -> Result<RefineryViscosityBinaryTargetResult> {
    if !temperature.value.is_finite() {
        return Err(AzothError::invalid_input(
            "temperature",
            "the common viscosity temperature must be finite",
        ));
    }
    let first_number = viscosity_blending_number(first_kinematic_viscosity)?;
    let second_number = viscosity_blending_number(second_kinematic_viscosity)?;
    let target_number = viscosity_blending_number(target_kinematic_viscosity)?;
    if first_number == second_number {
        return Err(AzothError::invalid_input(
            "first_kinematic_viscosity",
            "distinct source viscosities are required for a unique binary blend ratio",
        ));
    }
    let minimum = first_number.min(second_number);
    let maximum = first_number.max(second_number);
    if target_number < minimum || target_number > maximum {
        return Err(AzothError::invalid_input(
            "target_kinematic_viscosity",
            "the target viscosity must be bounded by the two source viscosities",
        ));
    }

    let first_mass_fraction = (target_number - second_number) / (first_number - second_number);
    if !first_mass_fraction.is_finite() || !(0.0..=1.0).contains(&first_mass_fraction) {
        return Err(AzothError::invalid_input(
            "first_source_mass_fraction",
            "the calculated binary blend mass fraction must be finite and bounded",
        ));
    }
    // numerics-ok: the class refuses a fraction outside `[0,1]` first, then clamps the same
    // value; the clamp only absorbs roundoff after the range is already proven.
    let first_mass_fraction = first_mass_fraction.clamp(0.0, 1.0);
    let second_mass_fraction = 1.0 - first_mass_fraction;

    let mut blend_number =
        first_mass_fraction * first_number + second_mass_fraction * second_number;
    blend_number = minimum.max(blend_number.min(maximum));
    let blend_viscosity = kinematic_viscosity(blend_number)?;

    Ok(RefineryViscosityBinaryTargetResult {
        first_source_mass_fraction: first_mass_fraction,
        second_source_mass_fraction: second_mass_fraction,
        viscosity_blending_number: blend_number,
        kinematic_viscosity: blend_viscosity,
        warnings: Vec::new(),
    })
}
