//! `eos.hydride_equilibrium_fugacity` - the hydrogen fugacity at desorption equilibrium.
//!
//! Spec: `specs/calcs/eos/hydride_equilibrium_fugacity.toml`.

use azoth_core::units::{MolarEnergy, MolarHeatCapacity, ThermodynamicTemperature, bars};
use azoth_core::{Result, apply_checks};

use crate::hydride_screening::{GAS_CONSTANT, STANDARD_FUGACITY};
use crate::results::HydrideEquilibriumFugacityResult;
use crate::spec_gen;

/// The hydrogen fugacity at which the desorption reaction is at equilibrium.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature, enthalpy or
///   entropy, or where the exponential leaves the finite positive range.
pub fn hydride_equilibrium_fugacity(
    t: ThermodynamicTemperature,
    desorption_enthalpy: MolarEnergy,
    desorption_entropy: MolarHeatCapacity,
) -> Result<HydrideEquilibriumFugacityResult> {
    let spec = &spec_gen::HYDRIDE_EQUILIBRIUM_FUGACITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "desorption_enthalpy" => Some(desorption_enthalpy.value),
            "desorption_entropy" => Some(desorption_entropy.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let ln_fugacity =
        (desorption_entropy.value - desorption_enthalpy.value / t.value) / GAS_CONSTANT;
    apply_checks(
        spec.derived_checks(),
        |name| (name == "ln_fugacity").then_some(ln_fugacity),
        &mut warnings,
    )?;

    Ok(HydrideEquilibriumFugacityResult {
        fugacity: bars(STANDARD_FUGACITY * ln_fugacity.exp()),
        warnings,
    })
}
