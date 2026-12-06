//! `eos.amine_total_heat_released` - the 50-step total CO2 heat per mole of amine.
//!
//! Spec: `specs/calcs/eos/amine_total_heat_released.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_mole};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::{KILOJOULES_PER_MOLE, heat_amine, total_heat};
use crate::results::AmineTotalHeatReleasedResult;
use crate::spec_gen;

/// The total heat released up to the stated CO2 loading, positive, per mole of amine.
///
/// # Errors
/// * [`AzothError::InvalidInput`] on an unknown amine, a non-finite input, or a
///   non-finite total.
/// * [`AzothError::OutOfRange`] on a non-positive absolute temperature.
pub fn amine_total_heat_released(
    amine_type: &str,
    amine_mass_fraction: f64,
    co2_loading: f64,
    t: ThermodynamicTemperature,
) -> Result<AmineTotalHeatReleasedResult> {
    let kind = heat_amine(amine_type)?;
    let spec = &spec_gen::AMINE_TOTAL_HEAT_RELEASED_SPEC;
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

    let total = total_heat(kind, amine_mass_fraction, co2_loading, t.value) * KILOJOULES_PER_MOLE;
    if !total.is_finite() {
        return Err(AzothError::invalid_input(
            "co2_loading",
            "the class's integral produced a non-finite total heat",
        ));
    }

    Ok(AmineTotalHeatReleasedResult {
        total_heat: joules_per_mole(total),
        warnings,
    })
}
