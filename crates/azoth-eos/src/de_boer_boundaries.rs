//! `eos.de_boer_boundaries` - the De Boer plot's three undersaturation boundaries.
//!
//! Spec: `specs/models/eos/de_boer_boundaries.toml`. The coefficients and the cap are
//! [`crate::de_boer`]'s.

use azoth_core::Result;
use azoth_core::units::{MassDensity, pascals};

use crate::de_boer::boundaries_bar;
use crate::results::DeBoerBoundariesResult;

/// Pascals per bar, for the class's bar-valued quadratics.
const PASCALS_PER_BAR: f64 = 1.0e5;

/// The three undersaturation boundaries at a density, in Pa.
///
/// # Errors
/// [`azoth_core::AzothError::OutOfRange`] if an input is outside the spec's hard range.
pub fn de_boer_boundaries(density: MassDensity) -> Result<DeBoerBoundariesResult> {
    let spec = &crate::model_gen::DE_BOER_BOUNDARIES_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "density" => Some(density.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let bounds = boundaries_bar(density.value);
    let to_pa = |bar: f64| pascals(bar * PASCALS_PER_BAR);

    Ok(DeBoerBoundariesResult {
        no_problem_pressure: to_pa(bounds[0]),
        slight_pressure: to_pa(bounds[1]),
        severe_pressure: to_pa(bounds[2]),
        warnings,
    })
}
