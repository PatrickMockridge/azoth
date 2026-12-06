//! `eos.parahydrogen_equilibrium_fraction` - the equilibrium para-hydrogen fraction.
//!
//! Spec: `specs/calcs/eos/parahydrogen_equilibrium_fraction.toml`.

use azoth_core::units::ThermodynamicTemperature;
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::equilibrium_para_fraction;
use crate::results::ParahydrogenEquilibriumFractionResult;
use crate::spec_gen;

/// The equilibrium para fraction of molecular hydrogen at `t`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
pub fn parahydrogen_equilibrium_fraction(
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenEquilibriumFractionResult> {
    let spec = &spec_gen::PARAHYDROGEN_EQUILIBRIUM_FRACTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(ParahydrogenEquilibriumFractionResult {
        para_fraction: equilibrium_para_fraction(t.value),
        warnings,
    })
}
