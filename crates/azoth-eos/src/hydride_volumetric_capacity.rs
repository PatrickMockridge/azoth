//! `eos.hydride_volumetric_capacity` - the crystallographic hydrogen mass density.
//!
//! Spec: `specs/calcs/eos/hydride_volumetric_capacity.toml`.

use azoth_core::units::{Volume, kilograms_per_cubic_meter};
use azoth_core::{Result, apply_checks};

use crate::hydride_screening::{AVOGADRO, HYDROGEN_ATOM_MOLAR_MASS, positive_count};
use crate::results::HydrideVolumetricCapacityResult;
use crate::spec_gen;

/// The ideal volumetric hydrogen capacity of a solid hydride.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive count or cell volume.
/// * [`azoth_core::AzothError::InvalidInput`] on a non-integral count.
pub fn hydride_volumetric_capacity(
    hydrogen_atoms_per_formula: f64,
    formula_units_per_cell: f64,
    cell_volume: Volume,
) -> Result<HydrideVolumetricCapacityResult> {
    let spec = &spec_gen::HYDRIDE_VOLUMETRIC_CAPACITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "hydrogen_atoms_per_formula" => Some(hydrogen_atoms_per_formula),
            "formula_units_per_cell" => Some(formula_units_per_cell),
            "cell_volume" => Some(cell_volume.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let atoms = positive_count("hydrogen_atoms_per_formula", hydrogen_atoms_per_formula)?;
    let units = positive_count("formula_units_per_cell", formula_units_per_cell)?;
    let hydrogen_density = atoms * units * HYDROGEN_ATOM_MOLAR_MASS / AVOGADRO / cell_volume.value;

    Ok(HydrideVolumetricCapacityResult {
        hydrogen_density: kilograms_per_cubic_meter(hydrogen_density),
        warnings,
    })
}
