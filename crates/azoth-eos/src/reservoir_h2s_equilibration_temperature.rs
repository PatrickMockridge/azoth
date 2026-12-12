//! `eos.reservoir_h2s_equilibration_temperature` - the buffer's temperature inversion.
//!
//! Spec: `specs/models/eos/reservoir_h2s_equilibration_temperature.toml`. The buffered H2S
//! rises with temperature, so a measured H2S inverts to the temperature at which the
//! pyrite-siderite buffer had it. The search is `ReservoirH2SEstimator`'s: 60 bisection
//! steps or 0.01 K, each step a full EOS buffer solution.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mineral_gas_solve::ReservoirFluid;
use crate::model_gen;
use crate::reservoir_h2s_estimator::{NCS_CALIBRATED_FE_CARBONATE_ACTIVITY, estimate, with_h2s};
use crate::results::ReservoirH2sEquilibrationTemperatureResult;

/// The search's default lower bound, K.
const DEFAULT_LOW_TEMPERATURE: f64 = 293.15;
/// The search's default upper bound, K.
const DEFAULT_HIGH_TEMPERATURE: f64 = 523.15;
/// The bisection stops when the bracket is this narrow, K.
const BISECTION_TOLERANCE: f64 = 0.01;
/// The bisection cap.
const BISECTION_MAX_ITERATIONS: u32 = 60;

/// The buffered H2S of a fluid at another temperature, in ppm.
fn buffered_ppm_at(
    fluid: &ReservoirFluid,
    temperature: f64,
    fe_carbonate_activity: f64,
    water_activity: f64,
) -> Result<f64> {
    let at = fluid.at_temperature(kelvins(temperature));
    Ok(estimate(&at, fe_carbonate_activity, water_activity, false)?
        .buffered
        .solve
        .ppm)
}

/// The temperature at which the buffered H2S equals a measured value.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a non-positive measured H2S, bounds that do not
///   satisfy `0 < low < high`, a fluid without methane or CO2, or an unresolvable name.
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, or an activity
///   outside `(0, 1]`.
/// * Whatever the flash refuses.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn reservoir_h2s_equilibration_temperature(
    components: &[&str],
    eos: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    measured_h2s_ppm: f64,
    fe_carbonate_activity: Option<f64>,
    water_activity: Option<f64>,
    sulfate_minerals_present: Option<bool>,
    low_temperature: Option<f64>,
    high_temperature: Option<f64>,
) -> Result<ReservoirH2sEquilibrationTemperatureResult> {
    let spec = &model_gen::RESERVOIR_H2S_EQUILIBRATION_TEMPERATURE_SPEC;
    let fe = fe_carbonate_activity.unwrap_or(NCS_CALIBRATED_FE_CARBONATE_ACTIVITY);
    let water = water_activity.unwrap_or(1.0);
    let _ = sulfate_minerals_present;
    let low = low_temperature.unwrap_or(DEFAULT_LOW_TEMPERATURE);
    let high = high_temperature.unwrap_or(DEFAULT_HIGH_TEMPERATURE);
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "measured_h2s_ppm" => Some(measured_h2s_ppm),
            "fe_carbonate_activity" => Some(fe),
            "water_activity" => Some(water),
            "low_temperature" => Some(low),
            "high_temperature" => Some(high),
            _ => None,
        },
        &mut warnings,
    )?;
    if !(low > 0.0 && high > low) {
        return Err(AzothError::invalid_input(
            "low_temperature",
            "Temperature bounds must satisfy 0 < low < high",
        ));
    }
    let (names, composition) = with_h2s(components, z)?;
    let fluid = ReservoirFluid::new(&names, eos, T, P, &composition)?;
    // The class's estimate is what would refuse a fluid without methane or CO2; checking
    // once here gives the same refusal before the first flash.
    if !fluid.has("methane") || !fluid.has("CO2") {
        return Err(AzothError::invalid_input(
            "components",
            "Fluid must contain methane and CO2",
        ));
    }

    let target = measured_h2s_ppm.ln();
    let f_low = buffered_ppm_at(&fluid, low, fe, water)?.ln() - target;
    let f_high = buffered_ppm_at(&fluid, high, fe, water)?.ln() - target;
    if f_low > 0.0 || f_high < 0.0 {
        return Ok(ReservoirH2sEquilibrationTemperatureResult {
            temperature: None,
            warnings,
        });
    }
    let mut lo = low;
    let mut hi = high;
    let mut iterations = 0;
    while iterations < BISECTION_MAX_ITERATIONS && hi - lo > BISECTION_TOLERANCE {
        iterations += 1;
        let mid = 0.5 * (lo + hi);
        if buffered_ppm_at(&fluid, mid, fe, water)?.ln() - target < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(ReservoirH2sEquilibrationTemperatureResult {
        temperature: Some(kelvins(0.5 * (lo + hi))),
        warnings,
    })
}
