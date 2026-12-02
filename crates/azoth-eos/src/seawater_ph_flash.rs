//! `eos.seawater_ph_flash` - NeqSim's `SeawaterPHflash`.
//!
//! Spec: `specs/models/eos/seawater_ph_flash.toml`. A fixed-salinity bulk seawater
//! solution carries one nominal mole and no phase split, so the class is a bracketed
//! temperature inversion of `h(T, P, S)`, not a flash. Its bracket is the cooling
//! envelope's 273.15-353 K; inside it the Newton step uses the solution's heat capacity
//! and any invalid or out-of-bracket candidate falls back to the bisection midpoint.

use azoth_core::units::{MolarEnergy, Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::algorithm_of;
use crate::model_gen;
use crate::results::SeawaterPhFlashResult;
use crate::seawater_phase::seawater_phase;

/// The class's default salinity, kg/kg solution.
const DEFAULT_SALINITY: f64 = 0.03516504;
/// The class's cooling envelope, K.
const LOW_TEMPERATURE: f64 = 273.15;
const HIGH_TEMPERATURE: f64 = 353.0;
/// The class's iteration cap.
const MAX_ITERATIONS: u32 = 60;

/// The temperature a fixed-salinity seawater solution reaches at a pressure and enthalpy.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `H` is not finite, or the target needs a temperature
///   outside the class's 273.15-353 K envelope.
/// * [`AzothError::OutOfRange`] if `P` or the salinity is outside `eos.seawater_phase`'s
///   envelope.
/// * [`AzothError::SolverNotConverged`] if the iteration reaches its 60-step cap.
#[allow(non_snake_case)] // `P` and `H` are the symbols in the chemistry
pub fn seawater_ph_flash(
    p: Pressure,
    h: MolarEnergy,
    salinity: Option<f64>,
) -> Result<SeawaterPhFlashResult> {
    let spec = &model_gen::SEAWATER_PH_FLASH_SPEC;
    let mut warnings = Vec::new();
    let salinity = salinity.unwrap_or(DEFAULT_SALINITY);
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(p.value),
            "H" => Some(h.value),
            "salinity" => Some(salinity),
            _ => None,
        },
        &mut warnings,
    )?;
    if !h.value.is_finite() {
        return Err(AzothError::invalid_input(
            "H",
            "the specified seawater enthalpy must be finite; the class refuses a non-finite \
             target",
        ));
    }
    let algorithm = algorithm_of(spec)?;

    let state_at = |t: f64| seawater_phase(kelvins(t), p, Some(salinity));
    let low_state = state_at(LOW_TEMPERATURE)?;
    let high_state = state_at(HIGH_TEMPERATURE)?;
    let low_enthalpy = low_state.enthalpy.value;
    let high_enthalpy = high_state.enthalpy.value;
    let tolerance = 1.0e-7_f64.max(low_enthalpy.abs().max(high_enthalpy.abs()) * 1.0e-11);
    if h.value < low_enthalpy - tolerance || h.value > high_enthalpy + tolerance {
        return Err(AzothError::invalid_input(
            "H",
            format!(
                "the specified enthalpy {:.9e} J/mol requires seawater outside \
                 {LOW_TEMPERATURE}-{HIGH_TEMPERATURE} K, whose enthalpies are {low_enthalpy:.9e} \
                 and {high_enthalpy:.9e} J/mol - the class's own message and refusal",
                h.value
            ),
        ));
    }

    let (mut low, mut high) = (LOW_TEMPERATURE, HIGH_TEMPERATURE);
    let start = algorithm.initial_temperature.unwrap_or(298.15);
    let mut temperature = start.clamp(low, high);
    let mut last_residual = f64::NAN;
    for iteration in 1..=MAX_ITERATIONS {
        let state = state_at(temperature)?;
        let residual = state.enthalpy.value - h.value;
        last_residual = residual;
        if residual.abs() <= tolerance {
            let mut result_warnings = warnings;
            result_warnings.extend(state.warnings);
            return Ok(SeawaterPhFlashResult {
                temperature: kelvins(temperature),
                enthalpy: state.enthalpy,
                phase: state.phase,
                salinity: state.salinity,
                iterations: iteration,
                residual: residual.abs() / h.value.abs().max(1.0),
                warnings: result_warnings,
            });
        }
        if residual > 0.0 {
            high = temperature;
        } else {
            low = temperature;
        }
        let candidate = temperature - residual / state.heat_capacity.value;
        temperature = if candidate.is_finite() && candidate > low && candidate < high {
            candidate
        } else {
            0.5 * (low + high)
        };
    }
    Err(AzothError::SolverNotConverged {
        iterations: MAX_ITERATIONS,
        residual: last_residual,
        tolerance,
    })
}
