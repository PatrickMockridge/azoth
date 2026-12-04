//! `eos.silica_scale_saturation` - NeqSim's silica saturation index.
//!
//! Spec: `specs/models/eos/silica_scale_saturation.toml`. A *direct* model: the index
//! is three logarithms, so no `algorithm` block.

use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::SilicaScaleSaturationResult;

/// The silica saturation index at a stated equilibrium constant.
///
/// `log10 a(H4SiO4) - 2 log10 a(H2O) - log10 K`, the class's own three-term
/// arithmetic. A `-inf` silicic-acid activity - a water with no dissolved silicon -
/// answers `-inf`; a NaN or `+inf` one is refused, as are a non-finite water activity
/// and a non-finite log K.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a non-finite activity or constant, other than the
/// permitted `-inf` silicic-acid activity.
pub fn silica_scale_saturation(
    log10_silicic_acid_activity: f64,
    log10_water_activity: f64,
    log10_dissolution_constant: f64,
) -> Result<SilicaScaleSaturationResult> {
    let spec = &model_gen::SILICA_SCALE_SATURATION_SPEC;
    let mut warnings = Vec::new();
    apply_checks(spec.input_checks(), |_| None, &mut warnings)?;

    if !(log10_silicic_acid_activity.is_finite()
        || log10_silicic_acid_activity == f64::NEG_INFINITY)
    {
        return Err(AzothError::invalid_input(
            "log10_silicic_acid_activity",
            "silica saturation requires a finite acid activity or -inf for absent silica",
        ));
    }
    if !log10_water_activity.is_finite() {
        return Err(AzothError::invalid_input(
            "log10_water_activity",
            "silica saturation requires a finite water activity",
        ));
    }
    if !log10_dissolution_constant.is_finite() {
        return Err(AzothError::invalid_input(
            "log10_dissolution_constant",
            "silica saturation requires a finite dissolution constant",
        ));
    }

    Ok(SilicaScaleSaturationResult {
        saturation_index: log10_silicic_acid_activity
            - 2.0 * log10_water_activity
            - log10_dissolution_constant,
        warnings,
    })
}
