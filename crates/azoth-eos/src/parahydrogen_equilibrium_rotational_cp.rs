//! `eos.parahydrogen_equilibrium_rotational_cp` - the equilibrium rotational Cp.
//!
//! Spec: `specs/calcs/eos/parahydrogen_equilibrium_rotational_cp.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram_kelvin};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::rotational_cp;
use crate::results::ParahydrogenEquilibriumRotationalCpResult;
use crate::spec_gen;

/// The rotational heat capacity of spin-equilibrated hydrogen at `t`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
pub fn parahydrogen_equilibrium_rotational_cp(
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenEquilibriumRotationalCpResult> {
    let spec = &spec_gen::PARAHYDROGEN_EQUILIBRIUM_ROTATIONAL_CP_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(ParahydrogenEquilibriumRotationalCpResult {
        heat_capacity: joules_per_kilogram_kelvin(rotational_cp(t.value, true)),
        warnings,
    })
}
