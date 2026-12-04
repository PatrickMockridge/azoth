//! `eos.naphthenate_precipitation_model` - NeqSim's naphthenate precipitation
//! scenario.
//!
//! Spec: `specs/models/eos/naphthenate_precipitation_model.toml`. The arithmetic is
//! in `crate::naphthenate`; this module marshals the SI inputs into the class's units
//! and the outcome back into SI outputs.

use azoth_core::Result;
use azoth_core::apply_checks;
use azoth_core::units::ThermodynamicTemperature;

use crate::model_gen;
use crate::naphthenate::{PhSource, Scenario};
use crate::results::NaphthenatePrecipitationModelResult;

/// The equilibrium state of an oil/water naphthenate scenario.
///
/// The class's `NaphthenatePrecipitationModel.run`: the acid and salt speciation,
/// the coupled soap/ARN precipitation solve, and the CO2-buffered pH route. The
/// inputs are SI; the class's own units are applied once inside.
///
/// # Errors
/// [`azoth_core::AzothError::InvalidInput`] for a non-finite or non-positive input,
/// an unknown pH source, or the CO2 route's missing pressure or alkalinity.
#[allow(non_snake_case, clippy::too_many_arguments)] // the signature is the spec's inputs
pub fn naphthenate_precipitation_model(
    oil_volume: f64,
    water_volume: f64,
    oil_density: f64,
    total_acid_number: f64,
    acid_molar_mass: f64,
    arn_concentration: f64,
    arn_molar_mass: f64,
    calcium_concentration: f64,
    sodium_concentration: f64,
    bicarbonate_concentration: f64,
    temperature: ThermodynamicTemperature,
    ionic_strength: Option<f64>,
    ph_source: Option<&str>,
    water_ph: Option<f64>,
    co2_partial_pressure: Option<f64>,
    pka: Option<f64>,
    log_partition_coefficient: Option<f64>,
    pksp_calcium_soap: Option<f64>,
    pk_arn: Option<f64>,
    calcium_soap_dissolution_enthalpy: Option<f64>,
    arn_formation_enthalpy: Option<f64>,
    calibrated: Option<bool>,
) -> Result<NaphthenatePrecipitationModelResult> {
    let spec = &model_gen::NAPHTHENATE_PRECIPITATION_MODEL_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "oil_volume" => Some(oil_volume),
            "water_volume" => Some(water_volume),
            "oil_density" => Some(oil_density),
            "total_acid_number" => Some(total_acid_number),
            "acid_molar_mass" => Some(acid_molar_mass),
            "arn_concentration" => Some(arn_concentration),
            "arn_molar_mass" => Some(arn_molar_mass),
            "calcium_concentration" => Some(calcium_concentration),
            "sodium_concentration" => Some(sodium_concentration),
            "bicarbonate_concentration" => Some(bicarbonate_concentration),
            "temperature" => Some(temperature.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let scenario = Scenario {
        oil_volume,
        water_volume,
        oil_density,
        total_acid_number: total_acid_number * 1000.0,
        acid_molar_mass: acid_molar_mass * 1000.0,
        arn_concentration: arn_concentration * 1.0e6,
        arn_molar_mass: arn_molar_mass * 1000.0,
        calcium: calcium_concentration * 1000.0,
        sodium: sodium_concentration * 1000.0,
        bicarbonate: bicarbonate_concentration * 1000.0,
        user_ionic_strength: ionic_strength.map(|value| value / 1000.0),
        temperature: temperature.value,
        ph_source: PhSource::parse(ph_source.unwrap_or("given"))?,
        water_ph: water_ph.unwrap_or(6.0),
        co2_partial_pressure: co2_partial_pressure.map_or(1.0, |value| value / 1.0e5),
        pka: pka.unwrap_or(4.9),
        log_partition_coefficient,
        pksp_calcium_soap: pksp_calcium_soap.unwrap_or(10.0),
        pk_arn: pk_arn.unwrap_or(14.4),
        calcium_soap_dissolution_enthalpy: calcium_soap_dissolution_enthalpy.unwrap_or(0.0),
        arn_formation_enthalpy: arn_formation_enthalpy.unwrap_or(0.0),
        calibrated: calibrated.unwrap_or(false),
    };

    let outcome = scenario.run()?;
    warnings.extend(outcome.warnings.iter().cloned());
    let risk = outcome.risk;

    Ok(NaphthenatePrecipitationModelResult {
        water_ph: outcome.water_ph,
        water_ph_before_precipitation: outcome.water_ph_before_precipitation,
        ionic_strength: outcome.ionic_strength * 1000.0,
        calcium_soap_saturation_ratio: outcome.calcium_soap_saturation_ratio,
        arn_saturation_ratio: outcome.arn_saturation_ratio,
        equilibrium_calcium_soap_saturation_ratio: outcome
            .equilibrium_calcium_soap_saturation_ratio,
        equilibrium_arn_saturation_ratio: outcome.equilibrium_arn_saturation_ratio,
        calcium_soap_onset_ph: scenario.calcium_soap_onset_ph(),
        arn_onset_ph: scenario.arn_onset_ph(),
        precipitated_calcium_soap_mass: scenario.precipitated_calcium_soap_mass(&outcome),
        precipitated_arn_naphthenate_mass: scenario.precipitated_arn_mass(&outcome),
        precipitated_arn_fraction: scenario.precipitated_arn_fraction(&outcome),
        precipitated_acid_fraction: scenario.precipitated_acid_fraction(&outcome),
        aqueous_organic_acid_concentration: scenario.aqueous_organic_acid(&outcome) * 1.0e-3,
        free_calcium_concentration: scenario.free_calcium(&outcome) * 1.0e-3,
        risk,
        risk_description: risk.description().to_owned(),
        warnings,
    })
}
