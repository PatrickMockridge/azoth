//! `eos.amine_molarity` - the molarity of an aqueous amine solution.
//!
//! Spec: `specs/calcs/eos/amine_molarity.toml`.

use azoth_core::units::{MolarMass, moles_per_cubic_meter};
use azoth_core::{AzothError, Result, apply_checks};

use crate::amine_absorption::molarity;
use crate::results::AmineMolarityResult;
use crate::spec_gen;

/// The amine molarity of an aqueous solution, by the class's density estimate.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-positive molar mass.
/// * [`AzothError::InvalidInput`] on a non-finite fraction or molar mass.
pub fn amine_molarity(
    amine_mass_fraction: f64,
    amine_molar_mass: MolarMass,
) -> Result<AmineMolarityResult> {
    let spec = &spec_gen::AMINE_MOLARITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "amine_mass_fraction" => Some(amine_mass_fraction),
            "amine_molar_mass" => Some(amine_molar_mass.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !amine_mass_fraction.is_finite() {
        return Err(AzothError::invalid_input(
            "amine_mass_fraction",
            "the class requires a finite amine mass fraction",
        ));
    }
    if !amine_molar_mass.value.is_finite() || amine_molar_mass.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "amine_molar_mass",
            "the class divides by the molar mass; it must be finite and positive",
        ));
    }

    let value = molarity(amine_mass_fraction, amine_molar_mass.value);
    if !value.is_finite() {
        return Err(AzothError::invalid_input(
            "amine_molar_mass",
            "the density estimate produced a non-finite molarity",
        ));
    }

    Ok(AmineMolarityResult {
        molarity: moles_per_cubic_meter(value),
        warnings,
    })
}
