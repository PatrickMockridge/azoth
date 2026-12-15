//! `reactions.amine_system_bubble_point` - `AmineSystem.calcBubblePointPressure` and
//! `getCO2PartialPressureRigorous` on the coupled electrolyte bubble search.
//!
//! The bubble pressure and its incipient vapour are `reactions.amine_electrolyte_bubble_pressure`'s
//! bracketed state. The rigorous CO2 partial pressure is phase 0's CO2 mole fraction times
//! that pressure. A bubble solve the class fails on is reported as absent values.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, CalcResult, Result, Warning};

use crate::amine_electrolyte_bubble_pressure::amine_electrolyte_bubble_pressure;
use crate::amine_system_flash::validate_configuration;
use crate::amine_system_state::amine_system_state;

const CHEMISTRY_SUPPORTED: &str = "mdea_co2_water";

/// Result of `reactions.amine_system_bubble_point`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineSystemBubblePointResult {
    /// Bubble-point pressure, absent when the bubble solve fails or is refused.
    pub bubble_pressure: Option<Pressure>,
    /// `x_CO2` of phase 0 times the bubble pressure, absent on the same failure.
    pub co2_partial_pressure_rigorous: Option<Pressure>,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineSystemBubblePointResult {
    const CALC_ID: &'static str = "reactions.amine_system_bubble_point";
    const FIELDS: &'static [&'static str] = &[
        "bubble_pressure",
        "co2_partial_pressure_rigorous",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// The bubble point and rigorous CO2 partial pressure of the closed MDEA/CO2/water slate.
///
/// # Errors
/// `InvalidInput` for an unknown amine type or another unsupported configuration;
/// `invalid_input`/`OutOfRange` from the builder's input checks.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn amine_system_bubble_point(
    amine_type: &str,
    temperature: Option<ThermodynamicTemperature>,
    pressure: Option<Pressure>,
    amine_mass_fraction: Option<f64>,
    co2_loading: Option<f64>,
    h2s_loading: Option<f64>,
    piperazine_mass_fraction: Option<f64>,
) -> Result<AmineSystemBubblePointResult> {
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
    match amine_electrolyte_bubble_pressure(
        CHEMISTRY_SUPPORTED,
        &state.components,
        &state.moles,
        state.temperature,
    ) {
        Ok(result) => {
            let co2 = state
                .components
                .iter()
                .position(|name| name == "CO2")
                .ok_or_else(|| {
                    AzothError::invalid_input("components", "the slate does not carry `CO2`")
                })?;
            let pressure = result.bubble_pressure;
            let co2_pressure = pascals(result.incipient_vapour_composition[co2] * pressure.value);
            let mut warnings = state.warnings;
            warnings.extend(result.warnings.iter().cloned());
            Ok(AmineSystemBubblePointResult {
                bubble_pressure: Some(pressure),
                co2_partial_pressure_rigorous: Some(co2_pressure),
                warnings,
            })
        }
        Err(AzothError::PropertyUnavailable { .. } | AzothError::SolverNotConverged { .. }) => {
            Ok(AmineSystemBubblePointResult {
                bubble_pressure: None,
                co2_partial_pressure_rigorous: None,
                warnings: state.warnings,
            })
        }
        Err(other) => Err(other),
    }
}
