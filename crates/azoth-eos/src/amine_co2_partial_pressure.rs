//! `eos.amine_co2_partial_pressure` - the Kent-Eisenberg CO2 partial pressure.
//!
//! Spec: `specs/calcs/eos/amine_co2_partial_pressure.toml`.

use azoth_core::units::{MolarConcentration, ThermodynamicTemperature, bars};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::{co2_partial_pressure, solubility_amine};
use crate::results::AmineCo2PartialPressureResult;
use crate::spec_gen;

/// The equilibrium CO2 partial pressure over a loaded amine solution.
///
/// # Errors
/// * [`AzothError::InvalidInput`] on an unknown amine, a non-finite input, or a
///   speciation that leaves the finite range.
/// * [`AzothError::OutOfRange`] on a non-positive temperature or molarity, or a
///   negative loading, which the class itself throws on.
pub fn amine_co2_partial_pressure(
    amine_type: &str,
    t: ThermodynamicTemperature,
    molarity: MolarConcentration,
    co2_loading: f64,
) -> Result<AmineCo2PartialPressureResult> {
    let kind = solubility_amine(amine_type)?;
    let spec = &spec_gen::AMINE_CO2_PARTIAL_PRESSURE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "molarity" => Some(molarity.value),
            "co2_loading" => Some(co2_loading),
            _ => None,
        },
        &mut warnings,
    )?;

    if !t.value.is_finite() || !molarity.value.is_finite() || !co2_loading.is_finite() {
        return Err(AzothError::invalid_input(
            "co2_loading",
            "the class requires finite temperature, molarity and loading",
        ));
    }

    let pressure = co2_partial_pressure(kind, t.value, molarity.value, co2_loading);
    if !pressure.is_finite() || pressure < 0.0 {
        return Err(AzothError::invalid_input(
            "co2_loading",
            "the class's speciation produced a non-finite or negative partial pressure",
        ));
    }

    Ok(AmineCo2PartialPressureResult {
        partial_pressure: bars(pressure),
        warnings,
    })
}
