//! `eos.amine_co2_heat_of_absorption` - the differential CO2 heat of absorption.
//!
//! Spec: `specs/calcs/eos/amine_co2_heat_of_absorption.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_mole};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::{KILOJOULES_PER_MOLE, co2_heat, heat_amine};
use crate::results::AmineCo2HeatOfAbsorptionResult;
use crate::spec_gen;

/// The differential heat released per mole of CO2 absorbed, at the stated state.
///
/// # Errors
/// * [`AzothError::InvalidInput`] on an unknown amine, a non-finite input, or a
///   non-finite heat.
/// * [`AzothError::OutOfRange`] on a non-positive absolute temperature.
pub fn amine_co2_heat_of_absorption(
    amine_type: &str,
    amine_mass_fraction: f64,
    co2_loading: f64,
    t: ThermodynamicTemperature,
) -> Result<AmineCo2HeatOfAbsorptionResult> {
    let kind = heat_amine(amine_type)?;
    let spec = &spec_gen::AMINE_CO2_HEAT_OF_ABSORPTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "amine_mass_fraction" => Some(amine_mass_fraction),
            "co2_loading" => Some(co2_loading),
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !amine_mass_fraction.is_finite() || !co2_loading.is_finite() || !t.value.is_finite() {
        return Err(AzothError::invalid_input(
            "co2_loading",
            "the class requires finite concentration, loading and temperature",
        ));
    }

    let heat = co2_heat(kind, amine_mass_fraction, co2_loading, t.value) * KILOJOULES_PER_MOLE;
    if !heat.is_finite() {
        return Err(AzothError::invalid_input(
            "co2_loading",
            "the class's correlation produced a non-finite heat of absorption",
        ));
    }

    Ok(AmineCo2HeatOfAbsorptionResult {
        heat: joules_per_mole(heat),
        warnings,
    })
}
