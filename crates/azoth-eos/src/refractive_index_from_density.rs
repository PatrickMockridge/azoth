//! `eos.refractive_index_from_density` - the refractive index from oil density.
//!
//! Spec: `specs/models/eos/refractive_index_from_density.toml`. The correlation is
//! [`crate::refractive_index`]'s.

use azoth_core::Result;
use azoth_core::units::MassDensity;

use crate::refractive_index::from_density;
use crate::results::RefractiveIndexFromDensityResult;

/// The refractive index estimated from a density.
///
/// # Errors
/// [`azoth_core::AzothError::OutOfRange`] if an input is outside the spec's hard range.
pub fn refractive_index_from_density(
    density: MassDensity,
) -> Result<RefractiveIndexFromDensityResult> {
    let spec = &crate::model_gen::REFRACTIVE_INDEX_FROM_DENSITY_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "density" => Some(density.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(RefractiveIndexFromDensityResult {
        refractive_index: from_density(density.value),
        warnings,
    })
}
