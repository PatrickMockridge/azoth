//! `eos.refractive_index_stability` - the refractive-index stability screen.
//!
//! Spec: `specs/models/eos/refractive_index_stability.toml`. The classification and the
//! dilution ratio are [`crate::refractive_index`]'s.

use azoth_core::Result;

use crate::refractive_index::{classify, dilution_ratio};
use crate::results::{RefractiveIndexStabilityResult, RiStability};

/// The margin, classification and critical dilution ratio of a crude.
///
/// Every input is optional: the margin needs both refractive indices, and the dilution
/// ratio needs the heptane fraction. A missing margin answers the class's conservative
/// `marginal` band rather than refusing.
///
/// # Errors
/// [`azoth_core::AzothError::OutOfRange`] if an input is outside the spec's hard range.
pub fn refractive_index_stability(
    oil_refractive_index: Option<f64>,
    onset_refractive_index: Option<f64>,
    heptane_fraction_at_onset: Option<f64>,
) -> Result<RefractiveIndexStabilityResult> {
    let spec = &crate::model_gen::REFRACTIVE_INDEX_STABILITY_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "oil_refractive_index" => oil_refractive_index,
            "onset_refractive_index" => onset_refractive_index,
            "heptane_fraction_at_onset" => heptane_fraction_at_onset,
            _ => None,
        },
        &mut warnings,
    )?;

    let margin = match (oil_refractive_index, onset_refractive_index) {
        (Some(oil), Some(onset)) => Some(oil - onset),
        _ => None,
    };
    let stability = margin.map_or(RiStability::Marginal, classify);

    Ok(RefractiveIndexStabilityResult {
        stability_margin: margin,
        stability,
        stability_description: stability.description().to_owned(),
        critical_dilution_ratio: dilution_ratio(heptane_fraction_at_onset),
        warnings,
    })
}
