//! `eos.hydride_desorption_gibbs_energy` - the Gibbs energy of hydrogen desorption.
//!
//! Spec: `specs/calcs/eos/hydride_desorption_gibbs_energy.toml`.

use azoth_core::units::{
    MolarEnergy, MolarHeatCapacity, Pressure, ThermodynamicTemperature, bars, joules_per_mole,
};
use azoth_core::{Result, apply_checks};

use crate::hydride_screening::{GAS_CONSTANT, STANDARD_FUGACITY};
use crate::results::HydrideDesorptionGibbsEnergyResult;
use crate::spec_gen;

/// The Gibbs energy of hydrogen desorption at a stated temperature and fugacity.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature, fugacity,
///   enthalpy or entropy.
pub fn hydride_desorption_gibbs_energy(
    t: ThermodynamicTemperature,
    hydrogen_fugacity: Pressure,
    desorption_enthalpy: MolarEnergy,
    desorption_entropy: MolarHeatCapacity,
) -> Result<HydrideDesorptionGibbsEnergyResult> {
    let spec = &spec_gen::HYDRIDE_DESORPTION_GIBBS_ENERGY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "hydrogen_fugacity" => Some(hydrogen_fugacity.value),
            "desorption_enthalpy" => Some(desorption_enthalpy.value),
            "desorption_entropy" => Some(desorption_entropy.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let standard_fugacity = bars(STANDARD_FUGACITY).value;
    let gibbs_energy = desorption_enthalpy.value - t.value * desorption_entropy.value
        + GAS_CONSTANT * t.value * (hydrogen_fugacity.value / standard_fugacity).ln();

    Ok(HydrideDesorptionGibbsEnergyResult {
        gibbs_energy: joules_per_mole(gibbs_energy),
        warnings,
    })
}
