//! `eos.langmuir_adsorption` - the Langmuir isotherm over the adsorption parameter table.
//!
//! Spec: `specs/calcs/eos/langmuir_adsorption.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, joules_per_mole, kelvins, moles_per_kilogram,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::adsorption_parameters::{corrected, lookup};
use crate::results::LangmuirAdsorptionResult;
use crate::spec_gen;

/// `LangmuirAdsorption.setDefaultParameters`'s `qmax[comp] = 5.0` mol/kg.
const DEFAULT_Q_MAX: f64 = 5.0;
/// `LangmuirAdsorption.setDefaultParameters`'s `kLangmuir[comp] = 0.1` 1/bar.
const DEFAULT_K: f64 = 0.1;
/// `LangmuirAdsorption.setDefaultParameters`'s `tempRef[comp] = 298.15` K.
const DEFAULT_TEMPERATURE_REFERENCE: f64 = 298.15;
/// `LangmuirAdsorption.setDefaultParameters`'s `heatOfAdsorption[comp] = -20000.0` J/mol.
const DEFAULT_HEAT_OF_ADSORPTION: f64 = -20000.0;

/// One component's Langmuir surface excess on a solid.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a negative partial pressure, a non-positive
///   temperature, or a non-finite input the range engine refuses.
/// * [`AzothError::InvalidInput`] on a non-finite result.
pub fn langmuir_adsorption(
    component: &str,
    solid: Option<&str>,
    partial_pressure: Pressure,
    t: ThermodynamicTemperature,
) -> Result<LangmuirAdsorptionResult> {
    let solid = solid.unwrap_or("AC");
    let spec = &spec_gen::LANGMUIR_ADSORPTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "partial_pressure" => Some(partial_pressure.value),
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !partial_pressure.value.is_finite() || !t.value.is_finite() {
        return Err(AzothError::invalid_input(
            "partial_pressure",
            "the class requires finite pressure and temperature",
        ));
    }

    let pressure_bar = partial_pressure.value / 1.0e5;
    let (q_max, k, heat, reference, parameters_found) = match lookup(component, solid) {
        Some(row) => (row.qmax, row.k_langmuir, row.dh_ads, row.tempref, true),
        None => (
            DEFAULT_Q_MAX,
            DEFAULT_K,
            DEFAULT_HEAT_OF_ADSORPTION,
            DEFAULT_TEMPERATURE_REFERENCE,
            false,
        ),
    };

    let k_corrected = corrected(k, heat, t.value, reference);
    let coverage = k_corrected * pressure_bar / (1.0 + k_corrected * pressure_bar);
    let surface_excess = q_max * coverage;
    let reported_coverage = if q_max < 1.0e-20 {
        0.0
    } else {
        surface_excess / q_max
    };

    if !surface_excess.is_finite() {
        return Err(AzothError::invalid_input(
            "partial_pressure",
            "the isotherm produced a non-finite surface excess",
        ));
    }

    Ok(LangmuirAdsorptionResult {
        surface_excess: moles_per_kilogram(surface_excess),
        coverage: reported_coverage,
        q_max: moles_per_kilogram(q_max),
        heat_of_adsorption: joules_per_mole(heat),
        reference_temperature: kelvins(reference),
        parameters_found,
        warnings,
    })
}
