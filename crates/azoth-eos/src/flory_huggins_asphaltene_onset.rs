//! `eos.flory_huggins_asphaltene_onset` - the model's onset pressures.
//!
//! NeqSim's `FloryHugginsAsphalteneModel.calculateOnsetPressure` and
//! `calculateLowerOnsetPressure`: a downward pressure scan on the precipitated mass
//! fraction, a bisection on each crossing. Spec:
//! `specs/models/eos/flory_huggins_asphaltene_onset.toml`. Oracle:
//! `validation/neqsim/captures/flory_huggins_probe.tsv`.
//!
//! **A start the oil is already precipitated at returns the start**, because the class's
//! `previousWasStable` begins false; the probe records that quirk beside the calibrated
//! state where the scan has a bracket.

use azoth_core::units::{
    MassDensity, MolarMass, MolarVolume, Pressure, ThermodynamicTemperature, pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::flory_huggins::{Config, onset_pressures};
use crate::flory_huggins_asphaltene::{config, mixture};
use crate::model_gen;
use crate::results::FloryHugginsAsphalteneOnsetResult;

/// The onset pressures of the Flory-Huggins asphaltene model.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one; if a
///   configuration value is outside the model's domain; or if the scan's bounds or steps
///   are not positive.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn flory_huggins_asphaltene_onset(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    eos: &str,
    asphalt_molar_volume: MolarVolume,
    asphaltene_solubility_parameter: f64,
    asphaltene_molar_mass: MolarMass,
    asphaltene_density: MassDensity,
    asphaltene_mass_fraction: f64,
    delta_rho_coefficient_a: f64,
    delta_rho_coefficient_b: f64,
    reference_temperature: ThermodynamicTemperature,
    temperature_coefficient: f64,
    solubility_parameter_method: &str,
    live_oil_basis: bool,
    number_of_asphaltene_fractions: f64,
    distribution_shape: f64,
    start_pressure: Pressure,
    min_pressure: Pressure,
    pressure_step: Pressure,
    onset_detection_threshold: f64,
    pressure_tolerance: Pressure,
) -> Result<FloryHugginsAsphalteneOnsetResult> {
    let spec = &model_gen::FLORY_HUGGINS_ASPHALTENE_ONSET_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "start_pressure" => Some(start_pressure.value),
            "min_pressure" => Some(min_pressure.value),
            "pressure_step" => Some(pressure_step.value),
            "pressure_tolerance" => Some(pressure_tolerance.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !start_pressure.value.is_finite()
        || start_pressure.value <= 0.0
        || !min_pressure.value.is_finite()
        || min_pressure.value <= 0.0
    {
        return Err(AzothError::invalid_input(
            "start_pressure",
            "the scan's pressures must be positive".to_owned(),
        ));
    }
    if start_pressure.value < min_pressure.value {
        return Err(AzothError::invalid_input(
            "start_pressure",
            "the start pressure must be at least the minimum".to_owned(),
        ));
    }
    if !pressure_step.value.is_finite() || pressure_step.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_step",
            "the step must be finite and positive".to_owned(),
        ));
    }
    if !pressure_tolerance.value.is_finite() || pressure_tolerance.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "pressure_tolerance",
            "the tolerance must be finite and positive".to_owned(),
        ));
    }
    if !onset_detection_threshold.is_finite() || onset_detection_threshold < 0.0 {
        return Err(AzothError::invalid_input(
            "onset_detection_threshold",
            "the threshold must be finite and non-negative".to_owned(),
        ));
    }

    let config: Config = config(
        asphalt_molar_volume,
        asphaltene_solubility_parameter,
        asphaltene_molar_mass,
        asphaltene_density,
        asphaltene_mass_fraction,
        delta_rho_coefficient_a,
        delta_rho_coefficient_b,
        reference_temperature,
        temperature_coefficient,
        solubility_parameter_method,
        live_oil_basis,
        number_of_asphaltene_fractions,
        distribution_shape,
    )?;
    let mixture = mixture(components, eos, z)?;
    let onsets = onset_pressures(
        &mixture,
        T.value,
        start_pressure.value,
        min_pressure.value,
        z,
        &config,
        pressure_step.value / 1.0e5,
        onset_detection_threshold,
        pressure_tolerance.value / 1.0e5,
    );

    Ok(FloryHugginsAsphalteneOnsetResult {
        onset_pressure: onsets.upper.map(pascals),
        lower_onset_pressure: onsets.lower.map(pascals),
        onset_found: onsets.upper.is_some(),
        warnings,
    })
}
