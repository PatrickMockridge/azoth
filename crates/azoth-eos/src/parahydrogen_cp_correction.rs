//! `eos.parahydrogen_cp_correction` - equilibrium minus frozen-normal rotational Cp.
//!
//! Spec: `specs/calcs/eos/parahydrogen_cp_correction.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram_kelvin};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::rotational_cp;
use crate::results::ParahydrogenCpCorrectionResult;
use crate::spec_gen;

/// The extra rotational heat capacity from spin-isomer equilibration at `t`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
pub fn parahydrogen_cp_correction(
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenCpCorrectionResult> {
    let spec = &spec_gen::PARAHYDROGEN_CP_CORRECTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let correction = rotational_cp(t.value, true) - rotational_cp(t.value, false);

    Ok(ParahydrogenCpCorrectionResult {
        heat_capacity: joules_per_kilogram_kelvin(correction),
        warnings,
    })
}
