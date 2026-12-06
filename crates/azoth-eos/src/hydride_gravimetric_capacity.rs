//! `eos.hydride_gravimetric_capacity` - the hydrogen mass fraction of a solid hydride.
//!
//! Spec: `specs/calcs/eos/hydride_gravimetric_capacity.toml`.

use azoth_core::units::MolarMass;
use azoth_core::{Result, apply_checks};

use crate::hydride_screening::{HYDROGEN_ATOM_MOLAR_MASS, positive_count};
use crate::results::HydrideGravimetricCapacityResult;
use crate::spec_gen;

/// The hydrogen mass fraction of a fully hydrogenated solid hydride.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive host molar mass, or on a
///   non-positive hydrogen count.
/// * [`azoth_core::AzothError::InvalidInput`] on a non-integral hydrogen count.
pub fn hydride_gravimetric_capacity(
    host_molar_mass: MolarMass,
    hydrogen_atoms_per_formula: f64,
) -> Result<HydrideGravimetricCapacityResult> {
    let spec = &spec_gen::HYDRIDE_GRAVIMETRIC_CAPACITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "host_molar_mass" => Some(host_molar_mass.value),
            "hydrogen_atoms_per_formula" => Some(hydrogen_atoms_per_formula),
            _ => None,
        },
        &mut warnings,
    )?;

    let atoms = positive_count("hydrogen_atoms_per_formula", hydrogen_atoms_per_formula)?;
    let hydrogen_mass = atoms * HYDROGEN_ATOM_MOLAR_MASS;
    let hydrogen_mass_fraction = hydrogen_mass / (host_molar_mass.value + hydrogen_mass);

    Ok(HydrideGravimetricCapacityResult {
        hydrogen_mass_fraction,
        warnings,
    })
}
