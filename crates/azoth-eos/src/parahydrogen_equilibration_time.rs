//! `eos.parahydrogen_equilibration_time` - the catalyst screening time constant.
//!
//! Spec: `specs/calcs/eos/parahydrogen_equilibration_time.toml`.

use azoth_core::units::{ThermodynamicTemperature, seconds};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::{catalyst as resolve_catalyst, equilibration_time};
use crate::results::ParahydrogenEquilibrationTimeResult;
use crate::spec_gen;

/// The first-order para/ortho equilibration time on one catalyst family.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
/// * [`azoth_core::AzothError::InvalidInput`] on an unknown catalyst name or the class's
///   no-catalyst family, whose answer is infinite.
pub fn parahydrogen_equilibration_time(
    t: ThermodynamicTemperature,
    catalyst: &str,
) -> Result<ParahydrogenEquilibrationTimeResult> {
    let spec = &spec_gen::PARAHYDROGEN_EQUILIBRATION_TIME_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let family = resolve_catalyst(catalyst)?;

    Ok(ParahydrogenEquilibrationTimeResult {
        time: seconds(equilibration_time(t.value, family)),
        warnings,
    })
}
