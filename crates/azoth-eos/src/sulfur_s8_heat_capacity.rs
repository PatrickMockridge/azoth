//! `eos.sulfur_s8_heat_capacity` - the NIST Shomate S8 ideal-gas heat capacity.
//!
//! Spec: `specs/calcs/eos/sulfur_s8_heat_capacity.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_mole_kelvin};
use azoth_core::{Result, apply_checks};

use crate::results::SulfurS8HeatCapacityResult;
use crate::spec_gen;
use crate::sulfur_data::s8_heat_capacity;

/// The S8 ideal-gas heat capacity on an S8 molecule basis, J/(mol*K).
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a temperature outside the Shomate fit's
///   298-6000 K.
pub fn sulfur_s8_heat_capacity(t: ThermodynamicTemperature) -> Result<SulfurS8HeatCapacityResult> {
    let spec = &spec_gen::SULFUR_S8_HEAT_CAPACITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(SulfurS8HeatCapacityResult {
        heat_capacity: joules_per_mole_kelvin(s8_heat_capacity(t.value)),
        warnings,
    })
}
