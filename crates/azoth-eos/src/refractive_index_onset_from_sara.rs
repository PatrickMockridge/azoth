//! `eos.refractive_index_onset_from_sara` - the onset refractive index from SARA fractions.
//!
//! Spec: `specs/models/eos/refractive_index_onset_from_sara.toml`. The correlation is
//! [`crate::refractive_index`]'s.

use azoth_core::Result;

use crate::refractive_index::onset_from_sara;
use crate::results::RefractiveIndexOnsetFromSaraResult;

/// The onset refractive index estimated from four SARA mass fractions.
///
/// The fractions are used as given; the class does not renormalise them.
///
/// # Errors
/// [`azoth_core::AzothError::OutOfRange`] if an input is outside the spec's hard range.
pub fn refractive_index_onset_from_sara(
    saturates: f64,
    aromatics: f64,
    resins: f64,
    asphaltenes: f64,
) -> Result<RefractiveIndexOnsetFromSaraResult> {
    let spec = &crate::model_gen::REFRACTIVE_INDEX_ONSET_FROM_SARA_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "saturates" => Some(saturates),
            "aromatics" => Some(aromatics),
            "resins" => Some(resins),
            "asphaltenes" => Some(asphaltenes),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(RefractiveIndexOnsetFromSaraResult {
        onset_refractive_index: onset_from_sara(saturates, aromatics, resins, asphaltenes),
        warnings,
    })
}
