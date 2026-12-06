//! `eos.parahydrogen_frozen_rotational_cp` - the frozen normal rotational Cp.
//!
//! Spec: `specs/calcs/eos/parahydrogen_frozen_rotational_cp.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram_kelvin};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::rotational_cp;
use crate::results::ParahydrogenFrozenRotationalCpResult;
use crate::spec_gen;

/// The rotational heat capacity of normal hydrogen at the frozen 0.25 composition.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
pub fn parahydrogen_frozen_rotational_cp(
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenFrozenRotationalCpResult> {
    let spec = &spec_gen::PARAHYDROGEN_FROZEN_ROTATIONAL_CP_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(ParahydrogenFrozenRotationalCpResult {
        heat_capacity: joules_per_kilogram_kelvin(rotational_cp(t.value, false)),
        warnings,
    })
}
