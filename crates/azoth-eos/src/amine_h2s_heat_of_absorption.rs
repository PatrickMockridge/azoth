//! `eos.amine_h2s_heat_of_absorption` - the H2S heat of absorption.
//!
//! Spec: `specs/calcs/eos/amine_h2s_heat_of_absorption.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_mole};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::{KILOJOULES_PER_MOLE, h2s_heat};
use crate::results::AmineH2sHeatOfAbsorptionResult;
use crate::spec_gen;

/// The heat released per mole of H2S absorbed, at the stated temperature.
///
/// # Errors
/// * [`AzothError::InvalidInput`] on a non-finite temperature or a non-finite heat.
/// * [`AzothError::OutOfRange`] on a non-positive absolute temperature.
pub fn amine_h2s_heat_of_absorption(
    t: ThermodynamicTemperature,
) -> Result<AmineH2sHeatOfAbsorptionResult> {
    let spec = &spec_gen::AMINE_H2S_HEAT_OF_ABSORPTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !t.value.is_finite() {
        return Err(AzothError::invalid_input(
            "T",
            "the class requires a finite temperature",
        ));
    }

    let heat = h2s_heat(t.value) * KILOJOULES_PER_MOLE;
    if !heat.is_finite() {
        return Err(AzothError::invalid_input(
            "T",
            "the class's correlation produced a non-finite heat of absorption",
        ));
    }

    Ok(AmineH2sHeatOfAbsorptionResult {
        heat: joules_per_mole(heat),
        warnings,
    })
}
