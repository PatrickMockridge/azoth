//! The `AmineSystem` builder slate shared by the flash and bubble-point accessors.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, Warning};

/// The slate and state `AmineSystem.createSystem` builds for one configuration.
pub(crate) struct AmineSystemState {
    pub(crate) components: Vec<String>,
    pub(crate) moles: Vec<f64>,
    pub(crate) temperature: ThermodynamicTemperature,
    pub(crate) pressure: Pressure,
    pub(crate) warnings: Vec<Warning>,
}

pub(crate) fn amine_system_state(
    amine_type: &str,
    temperature: Option<ThermodynamicTemperature>,
    pressure: Option<Pressure>,
    amine_mass_fraction: Option<f64>,
    co2_loading: Option<f64>,
    h2s_loading: Option<f64>,
    piperazine_mass_fraction: Option<f64>,
) -> Result<AmineSystemState> {
    let built = azoth_eos::amine_system(
        amine_type,
        temperature,
        pressure,
        amine_mass_fraction,
        co2_loading,
        h2s_loading,
        piperazine_mass_fraction,
    )?;
    Ok(AmineSystemState {
        components: built.components,
        moles: built
            .component_moles
            .into_iter()
            .map(|amount| amount.value)
            .collect(),
        temperature: built.temperature,
        pressure: built.pressure,
        warnings: built.warnings,
    })
}
