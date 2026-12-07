//! `eos.sips_adsorption` - the Sips isotherm over the adsorption parameter table.
//!
//! Spec: `specs/calcs/eos/sips_adsorption.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, joules_per_mole, kelvins, moles_per_kilogram,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::adsorption_parameters::{corrected, lookup};
use crate::results::SipsAdsorptionResult;
use crate::spec_gen;

/// `SipsAdsorption.setDefaultParameters`'s `qmax[comp] = 5.0` mol/kg.
const DEFAULT_Q_MAX: f64 = 5.0;
/// `SipsAdsorption.setDefaultParameters`'s `kSips[comp] = 0.1` 1/bar.
const DEFAULT_K: f64 = 0.1;
/// `SipsAdsorption.setDefaultParameters`'s `nSips[comp] = 1.2`.
const DEFAULT_N: f64 = 1.2;
/// `SipsAdsorption.setDefaultParameters`'s `tempRef[comp] = 298.15` K.
const DEFAULT_TEMPERATURE_REFERENCE: f64 = 298.15;
/// `SipsAdsorption.setDefaultParameters`'s `heatOfAdsorption[comp] = -20000.0` J/mol.
const DEFAULT_HEAT_OF_ADSORPTION: f64 = -20000.0;

/// One component's Sips surface excess on a solid.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a negative partial pressure, a non-positive
///   temperature, or a non-finite input the range engine refuses.
/// * [`AzothError::InvalidInput`] on a non-finite result.
pub fn sips_adsorption(
    component: &str,
    partial_pressure: Pressure,
    t: ThermodynamicTemperature,
    solid: Option<&str>,
) -> Result<SipsAdsorptionResult> {
    let solid = solid.unwrap_or("AC");
    let spec = &spec_gen::SIPS_ADSORPTION_SPEC;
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
    let (q_max, k, n, heat, reference, parameters_found) = match lookup(component, solid) {
        Some(row) => (
            row.qmax,
            row.k_sips,
            row.n_sips,
            row.dh_ads,
            row.tempref,
            true,
        ),
        None => (
            DEFAULT_Q_MAX,
            DEFAULT_K,
            DEFAULT_N,
            DEFAULT_HEAT_OF_ADSORPTION,
            DEFAULT_TEMPERATURE_REFERENCE,
            false,
        ),
    };

    let k_corrected = corrected(k, heat, t.value, reference);
    let surface_excess = if pressure_bar > 0.0 && n > 0.0 {
        let k_pow = (k_corrected * pressure_bar).powf(1.0 / n);
        q_max * k_pow / (1.0 + k_pow)
    } else {
        0.0
    };
    let coverage = if q_max < 1.0e-20 {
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

    Ok(SipsAdsorptionResult {
        surface_excess: moles_per_kilogram(surface_excess),
        coverage,
        q_max: moles_per_kilogram(q_max),
        n_sips: n,
        heat_of_adsorption: joules_per_mole(heat),
        reference_temperature: kelvins(reference),
        parameters_found,
        warnings,
    })
}
