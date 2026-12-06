//! `eos.sulfur_species_data` - one S2-S8 row of the NIST-JANAF reference table.
//!
//! Spec: `specs/calcs/eos/sulfur_species_data.toml`.

use azoth_core::units::{joules_per_mole, joules_per_mole_kelvin};
use azoth_core::{AzothError, Result};

use crate::results::SulfurSpeciesDataResult;
use crate::sulfur_data::SPECIES;

/// The reference data of one sulfur allotrope.
///
/// # Errors
/// * [`AzothError::InvalidInput`] on an allotrope name other than `s2` through `s8`.
pub fn sulfur_species_data(allotrope: &str) -> Result<SulfurSpeciesDataResult> {
    let atoms: u32 = match allotrope {
        "s2" => 2,
        "s3" => 3,
        "s4" => 4,
        "s5" => 5,
        "s6" => 6,
        "s7" => 7,
        "s8" => 8,
        other => {
            return Err(AzothError::invalid_input(
                "allotrope",
                format!("{other} is not one of s2, s3, s4, s5, s6, s7 or s8"),
            ));
        }
    };
    let species = &SPECIES[(atoms - 2) as usize];

    Ok(SulfurSpeciesDataResult {
        enthalpy_298: joules_per_mole(species.enthalpy_298),
        entropy_298: joules_per_mole_kelvin(species.entropy_298),
        reference_heat_capacity: joules_per_mole_kelvin(species.heat_capacity),
        warnings: Vec::new(),
    })
}
