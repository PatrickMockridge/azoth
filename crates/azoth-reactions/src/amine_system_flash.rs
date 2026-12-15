//! `reactions.amine_system_flash` - the `AmineSystem.runTPflash` slate on the coupled
//! electrolyte flash.
//!
//! The builder configuration is `eos.amine_system`'s own, and the flash is the coupled
//! vapour-aqueous equilibrium of `reactions.amine_electrolyte_tp_flash`. The aqueous pH is
//! that phase's activity pH: phase 1 in a two-phase state and phase 0 in the one-aqueous
//! state.

use azoth_core::units::{MolarEnergy, Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, CalcResult, Result, Warning};

use crate::amine_electrolyte_tp_flash::amine_electrolyte_tp_flash;
use crate::amine_system_state::amine_system_state;
use crate::unported;

const CHEMISTRY_SUPPORTED: &str = "mdea_co2_water";

/// Result of `reactions.amine_system_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineSystemFlashResult {
    /// Number of phases: gas plus aqueous, or one aqueous phase.
    pub phase_count: u32,
    /// Phase labels in phase order.
    pub phase_type: Vec<String>,
    /// Mole fraction of the overall mixture in each phase.
    pub phase_fractions: Vec<f64>,
    /// Each phase's component amounts, one row per phase, one column per component.
    pub phase_moles: Vec<Vec<f64>>,
    /// Each phase's composition, one row per phase, one column per component.
    pub phase_composition: Vec<Vec<f64>>,
    /// Gas-phase mole fraction, or zero for the one-aqueous state.
    pub vapour_fraction: f64,
    /// Activity pH of the aqueous phase.
    pub aqueous_ph: f64,
    /// Phase-mole weighted molar enthalpy.
    pub molar_enthalpy: MolarEnergy,
    /// Largest molecular phase log-fugacity residual.
    pub max_log_fugacity_residual: f64,
    /// Largest active reaction log residual.
    pub max_reaction_log_residual: f64,
    /// Largest non-charge element-balance residual, mol.
    pub max_element_residual: f64,
    /// Absolute net charge of the returned inventory, mol.
    pub max_charge_moles: f64,
    /// Chemistry updates applied by the coupled loop.
    pub iterations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineSystemFlashResult {
    const CALC_ID: &'static str = "reactions.amine_system_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_type",
        "phase_fractions",
        "phase_moles",
        "phase_composition",
        "vapour_fraction",
        "aqueous_ph",
        "molar_enthalpy",
        "max_log_fugacity_residual",
        "max_reaction_log_residual",
        "max_element_residual",
        "max_charge_moles",
        "iterations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(crate) fn validate_configuration(
    amine_type: &str,
    h2s_loading: Option<f64>,
    piperazine_mass_fraction: Option<f64>,
) -> Result<()> {
    match amine_type {
        "mdea" => {}
        "mea" => return Err(unported::refuse("amine_type=mea")),
        "dea" => return Err(unported::refuse("amine_type=dea")),
        "amdea" => return Err(unported::refuse("amine_type=amdea")),
        other => {
            return Err(AzothError::invalid_input(
                "amine_type",
                format!("{other} is not one of mea, dea, mdea or amdea"),
            ));
        }
    }
    if h2s_loading.is_some() {
        return Err(unported::refuse("h2s_loading@amine_type=mdea"));
    }
    if piperazine_mass_fraction.is_some() {
        return Err(unported::refuse("piperazine_mass_fraction@amine_type=mdea"));
    }
    Ok(())
}

/// The `AmineSystem.runTPflash` state of the closed MDEA/CO2/water slate.
///
/// # Errors
/// `InvalidInput` for an unknown amine type or another unsupported configuration;
/// `PropertyUnavailable`/`SolverNotConverged` from the coupled flash.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn amine_system_flash(
    amine_type: &str,
    temperature: Option<ThermodynamicTemperature>,
    pressure: Option<Pressure>,
    amine_mass_fraction: Option<f64>,
    co2_loading: Option<f64>,
    h2s_loading: Option<f64>,
    piperazine_mass_fraction: Option<f64>,
) -> Result<AmineSystemFlashResult> {
    validate_configuration(amine_type, h2s_loading, piperazine_mass_fraction)?;
    let state = amine_system_state(
        amine_type,
        temperature,
        pressure,
        amine_mass_fraction,
        co2_loading,
        h2s_loading,
        piperazine_mass_fraction,
    )?;
    let flashed = amine_electrolyte_tp_flash(
        CHEMISTRY_SUPPORTED,
        &state.components,
        &state.moles,
        state.temperature,
        state.pressure,
    )?;
    let mut warnings = state.warnings;
    warnings.extend(flashed.warnings.iter().cloned());
    Ok(AmineSystemFlashResult {
        phase_count: flashed.phase_count,
        phase_type: flashed.phase_type,
        phase_fractions: flashed.phase_fractions,
        phase_moles: flashed.phase_moles,
        phase_composition: flashed.phase_composition,
        vapour_fraction: flashed.vapour_fraction,
        aqueous_ph: flashed.aqueous_ph,
        molar_enthalpy: flashed.molar_enthalpy,
        max_log_fugacity_residual: flashed.max_log_fugacity_residual,
        max_reaction_log_residual: flashed.max_reaction_log_residual,
        max_element_residual: flashed.max_element_residual,
        max_charge_moles: flashed.max_charge_moles,
        iterations: flashed.iterations,
        warnings,
    })
}
