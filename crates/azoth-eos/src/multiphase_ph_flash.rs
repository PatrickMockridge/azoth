//! The temperature at which a multiphase flash carries a target molar enthalpy.
//!
//! NeqSim's `PHflash` iterates on its own flash; this solves the same equation on
//! [`tp_multiflash`], the flash a caller enables with `multiPhaseCheck`.

use azoth_core::Result;
use azoth_core::units::{MolarEnergy, Pressure, joules_per_mole, kelvins};

use crate::mixture::Mixture;
use crate::molar_enthalpy_entropy::{IdealGasModel, molar_enthalpy_entropy};
use crate::ph_flash::ph_flash;
use crate::results::TpMultiflashResult;
use crate::tp_multiflash::tp_multiflash;

const TOLERANCE: f64 = 1.0e-8;
const STALL_TOLERANCE: f64 = 1.0e-6;
const STALL_ITERATIONS: u32 = 15;
const MAX_ITERATIONS: u32 = 200;
const MAX_STEP: f64 = 10.0;
const RETRY_LIMIT: u32 = 15;

struct Evaluation {
    enthalpy: f64,
    heat_capacity: f64,
    flash: TpMultiflashResult,
}

fn evaluate(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    p: Pressure,
    z: &[f64],
    temperature: f64,
) -> Result<Evaluation> {
    let flash = tp_multiflash(mixture, kelvins(temperature), p, z)?;
    let mut enthalpy = 0.0;
    let mut heat_capacity = 0.0;
    for index in 0..flash.phase_count as usize {
        let state = molar_enthalpy_entropy(
            mixture,
            ideal_gas,
            kelvins(temperature),
            p,
            &flash.x[index],
            flash.z_factor[index],
        )?;
        let fraction = flash.phase_fractions[index];
        enthalpy += fraction * state.h.value;
        heat_capacity += fraction * state.cp.value;
    }
    Ok(Evaluation {
        enthalpy,
        heat_capacity,
        flash,
    })
}

/// Invert `H(T, P) = target` on the multiphase flash, starting from an optional
/// three-phase state at the guess temperature.
///
/// # Errors
/// [`AzothError::InvalidInput`] for an invalid feed, [`AzothError::OutOfRange`] if no
/// temperature in the bracket carries the target, and any flash or property failure.
#[allow(clippy::too_many_arguments)] // the flash, its enthalpy basis and the three start state values
pub fn multiphase_ph_flash(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    p: Pressure,
    target: MolarEnergy,
    z: &[f64],
    start_temperature: Option<f64>,
    start_enthalpy: Option<f64>,
    start_heat_capacity: Option<f64>,
) -> Result<(f64, TpMultiflashResult)> {
    let target_value = target.value;
    let scale = if target_value == 0.0 {
        1.0
    } else {
        target_value.abs()
    };

    let mut temperature;
    let mut value;
    let mut heat_capacity;
    if let (Some(t0), Some(h0)) = (start_temperature, start_enthalpy) {
        temperature = t0;
        value = h0;
        heat_capacity = start_heat_capacity.unwrap_or(100.0);
    } else {
        temperature = ph_flash(mixture, ideal_gas, p, joules_per_mole(target_value), z)?
            .temperature
            .value;
        let evaluation = evaluate(mixture, ideal_gas, p, z, temperature)?;
        value = evaluation.enthalpy;
        heat_capacity = evaluation.heat_capacity;
    }

    let mut iterations = 1_u32;
    let mut error: f64 = 1.0;
    let mut error_old: f64 = 1.0e10;
    let mut factor: f64 = 0.8;
    let mut correct_factor = true;
    let mut retries = 0_u32;
    let mut previous_inverse_temperature: Option<f64> = None;
    let mut previous_residual: Option<f64> = None;
    let mut best_error = f64::INFINITY;
    let mut without_improvement = 0_u32;

    let final_flash = loop {
        if error.abs() > error_old.abs() && factor > 0.1 && correct_factor {
            factor *= 0.5;
        } else if error.abs() < error_old.abs() && correct_factor {
            factor = f64::from(iterations) / (f64::from(iterations) + 1.0);
        }
        iterations += 1;

        let old_inverse = 1.0 / temperature;
        let residual = (value - target_value) / scale;
        let mut derivative = -temperature * temperature * heat_capacity / scale;
        if !derivative.is_finite() || derivative == 0.0 {
            derivative = -temperature * temperature * 100.0 / scale;
        }
        let mut correction = factor * residual / derivative;
        if let (Some(previous_residual), Some(previous_inverse)) =
            (previous_residual, previous_inverse_temperature)
            && old_inverse != previous_inverse
            && residual.abs() < previous_residual.abs()
        {
            let secant = (residual - previous_residual) / (old_inverse - previous_inverse);
            if secant.is_finite() && secant < 0.0 {
                let ratio = secant / derivative;
                if (0.1..=10.0).contains(&ratio) {
                    correction = residual / secant;
                }
            }
        }
        previous_inverse_temperature = Some(old_inverse);
        previous_residual = Some(residual);

        let new_inverse = old_inverse - correction;
        let mut candidate;
        if !new_inverse.is_finite() || new_inverse <= 0.0 {
            candidate = if residual < 0.0 {
                temperature + MAX_STEP
            } else {
                (temperature - MAX_STEP).max(0.1)
            };
            correct_factor = false;
        } else {
            candidate = 1.0 / new_inverse;
            if !candidate.is_finite() || candidate <= 0.0 {
                candidate = (temperature - MAX_STEP).max(0.1);
                correct_factor = false;
            } else if (temperature - candidate).abs() > MAX_STEP {
                candidate = temperature - (temperature - candidate).signum() * MAX_STEP;
                correct_factor = false;
            } else {
                correct_factor = true;
            }
        }
        candidate = candidate.clamp(0.1, 1.0e10);

        let next = loop {
            match evaluate(mixture, ideal_gas, p, z, candidate) {
                Ok(next) => break next,
                Err(err) => {
                    retries += 1;
                    if retries > RETRY_LIMIT {
                        return Err(err);
                    }
                    candidate = 0.5 * (candidate + temperature);
                    if (candidate - temperature).abs() < 1.0e-9 {
                        return Err(err);
                    }
                }
            }
        };
        let next_flash = next.flash;

        temperature = candidate;
        value = next.enthalpy;
        heat_capacity = next.heat_capacity;
        error_old = error;
        error = ((value - target_value) / scale).abs();

        if error + error_old <= TOLERANCE && iterations >= 3 {
            break next_flash;
        }
        if error < best_error {
            best_error = error;
            without_improvement = 0;
        } else {
            without_improvement += 1;
        }
        if without_improvement >= STALL_ITERATIONS && error < STALL_TOLERANCE {
            break next_flash;
        }
        if iterations >= MAX_ITERATIONS {
            break next_flash;
        }
    };

    Ok((temperature, final_flash))
}

/// The temperature at which a multiphase flash at `p` carries `target` molar enthalpy.
///
/// # Errors
/// [`AzothError::InvalidInput`] for an invalid feed, [`AzothError::OutOfRange`] if no
/// temperature in the bracket carries the target, and any flash or property failure.
pub fn multiphase_ph_temperature(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    p: Pressure,
    target: MolarEnergy,
    z: &[f64],
) -> Result<f64> {
    let (temperature, _) = multiphase_ph_flash(mixture, ideal_gas, p, target, z, None, None, None)?;
    Ok(temperature)
}
