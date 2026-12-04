//! `eos.de_boer_asphaltene_screening` - the De Boer plot's screening of a crude.
//!
//! Spec: `specs/models/eos/de_boer_asphaltene_screening.toml`. The boundaries and the risk
//! arithmetic are [`crate::de_boer`]'s.

use azoth_core::Result;
use azoth_core::units::{MassDensity, Pressure, pascals};

use crate::de_boer::{MINIMUM_CRITICAL_BAR, boundaries_bar, classify, risk_index};
use crate::results::DeBoerAsphalteneScreeningResult;

/// Pascals per bar, for the class's bar-valued quadratics.
const PASCALS_PER_BAR: f64 = 1.0e5;
/// Bars per pascal, for the class's bar-valued difference.
const BARS_PER_PASCAL: f64 = 1.0e-5;
/// The class's specific gravity reference density, kg/m3.
const WATER_DENSITY: f64 = 1000.0;

/// The undersaturation, API gravity, risk index and De Boer classification of a crude.
///
/// # Errors
/// [`azoth_core::AzothError::OutOfRange`] if an input is outside the spec's hard range.
pub fn de_boer_asphaltene_screening(
    reservoir_pressure: Pressure,
    saturation_pressure: Pressure,
    in_situ_density: MassDensity,
    asphaltene_content: Option<f64>,
) -> Result<DeBoerAsphalteneScreeningResult> {
    let spec = &crate::model_gen::DE_BOER_ASPHALTENE_SCREENING_SPEC;
    let mut warnings = Vec::new();
    azoth_core::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "reservoir_pressure" => Some(reservoir_pressure.value),
            "saturation_pressure" => Some(saturation_pressure.value),
            "in_situ_density" => Some(in_situ_density.value),
            "asphaltene_content" => asphaltene_content,
            _ => None,
        },
        &mut warnings,
    )?;

    let delta_bar = (reservoir_pressure.value - saturation_pressure.value) * BARS_PER_PASCAL;
    let bounds = boundaries_bar(in_situ_density.value);
    let critical_bar = if bounds[0] <= 0.0 {
        MINIMUM_CRITICAL_BAR
    } else {
        bounds[0]
    };
    let content = asphaltene_content.unwrap_or(0.0);
    let risk = classify(delta_bar, bounds);

    let specific_gravity = in_situ_density.value / WATER_DENSITY;
    let api_gravity = if specific_gravity <= 0.0 {
        None
    } else {
        Some(141.5 / specific_gravity - 131.5)
    };

    Ok(DeBoerAsphalteneScreeningResult {
        undersaturation_pressure: pascals(delta_bar * PASCALS_PER_BAR),
        critical_undersaturation_pressure: pascals(critical_bar * PASCALS_PER_BAR),
        api_gravity,
        risk_index: risk_index(delta_bar, bounds[0], content),
        risk,
        risk_description: risk.description().to_owned(),
        warnings,
    })
}
