//! `eos.hydride_equilibrium_temperature` - the temperature at desorption equilibrium.
//!
//! Spec: `specs/calcs/eos/hydride_equilibrium_temperature.toml`.

use azoth_core::units::{MolarEnergy, MolarHeatCapacity, Pressure, bars, kelvins};
use azoth_core::{Result, apply_checks};

use crate::hydride_screening::{GAS_CONSTANT, STANDARD_FUGACITY};
use crate::results::HydrideEquilibriumTemperatureResult;
use crate::spec_gen;

/// The temperature at which the desorption reaction is at equilibrium.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive fugacity, enthalpy or
///   entropy, or where the denominator is not positive.
pub fn hydride_equilibrium_temperature(
    hydrogen_fugacity: Pressure,
    desorption_enthalpy: MolarEnergy,
    desorption_entropy: MolarHeatCapacity,
) -> Result<HydrideEquilibriumTemperatureResult> {
    let spec = &spec_gen::HYDRIDE_EQUILIBRIUM_TEMPERATURE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "hydrogen_fugacity" => Some(hydrogen_fugacity.value),
            "desorption_enthalpy" => Some(desorption_enthalpy.value),
            "desorption_entropy" => Some(desorption_entropy.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let standard_fugacity = bars(STANDARD_FUGACITY).value;
    let fugacity_denominator = desorption_entropy.value
        - GAS_CONSTANT * (hydrogen_fugacity.value / standard_fugacity).ln();
    apply_checks(
        spec.derived_checks(),
        |name| (name == "fugacity_denominator").then_some(fugacity_denominator),
        &mut warnings,
    )?;

    Ok(HydrideEquilibriumTemperatureResult {
        t: kelvins(desorption_enthalpy.value / fugacity_denominator),
        warnings,
    })
}
