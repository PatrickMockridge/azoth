//! `eos.reservoir_mercury_saturation_temperature` - the sulfide limit's temperature
//! inverse.
//!
//! Spec: `specs/models/eos/reservoir_mercury_saturation_temperature.toml`. The sulfide
//! limit rises with temperature, so a mercury content inverts to the temperature at which
//! the sulfide has that limit. The search is `ReservoirMercuryEstimator`'s: 60 bisection
//! steps or 0.01 K, each step a full EOS estimate at the fluid's pressure.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mineral_gas_solve::ReservoirFluid;
use crate::model_gen;
use crate::reservoir_mercury_estimator::{
    Settings, buffer_components, caller_measured, estimate, measurement_components, settings,
};
use crate::results::ReservoirMercurySaturationTemperatureResult;

/// The search's default lower bound, K.
const DEFAULT_LOW_TEMPERATURE: f64 = 293.15;
/// The search's default upper bound, K.
const DEFAULT_HIGH_TEMPERATURE: f64 = 523.15;
/// The bisection stops when the bracket is this narrow, K.
const BISECTION_TOLERANCE: f64 = 0.01;
/// The bisection cap.
const BISECTION_MAX_ITERATIONS: u32 = 60;

/// The sulfide limit of a fluid at another temperature.
fn sulfide_limit_at(
    measure_fluid: &ReservoirFluid,
    buffer_fluid: &ReservoirFluid,
    temperature: f64,
    settings: &Settings,
    measured: Option<f64>,
) -> Result<f64> {
    let measure = measure_fluid.at_temperature(kelvins(temperature));
    let buffer = buffer_fluid.at_temperature(kelvins(temperature));
    Ok(estimate(&measure, &buffer, settings, measured)?.sulfide_limit)
}

/// The temperature at which a mercury content equals the sulfide limit.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for a non-positive mercury content, bounds that do not
///   satisfy `0 < low < high`, a fluid without methane or CO2, or an unknown enum.
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, or an activity
///   outside `(0, 1]`.
/// * Whatever the flash refuses.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn reservoir_mercury_saturation_temperature(
    components: &[&str],
    eos: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    mercury_mole_fraction: f64,
    sulfide_phase: Option<&str>,
    hydrogen_sulfide_basis: Option<&str>,
    mercury_sulfide_activity: Option<f64>,
    fe_carbonate_activity: Option<f64>,
    water_activity: Option<f64>,
    low_temperature: Option<f64>,
    high_temperature: Option<f64>,
) -> Result<ReservoirMercurySaturationTemperatureResult> {
    let spec = &model_gen::RESERVOIR_MERCURY_SATURATION_TEMPERATURE_SPEC;
    let settings = settings(
        sulfide_phase,
        hydrogen_sulfide_basis,
        mercury_sulfide_activity,
        fe_carbonate_activity,
        water_activity,
    )?;
    let low = low_temperature.unwrap_or(DEFAULT_LOW_TEMPERATURE);
    let high = high_temperature.unwrap_or(DEFAULT_HIGH_TEMPERATURE);
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "mercury_mole_fraction" => Some(mercury_mole_fraction),
            "mercury_sulfide_activity" => Some(settings.mercury_sulfide_activity),
            "fe_carbonate_activity" => Some(settings.fe_carbonate_activity),
            "water_activity" => Some(settings.water_activity),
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
    let measured = caller_measured(components, z);
    let (measure_names, measure_z) = measurement_components(components, z)?;
    let (buffer_names, buffer_z) = buffer_components(components, z)?;
    let measure_fluid = ReservoirFluid::new(&measure_names, eos, T, P, &measure_z)?;
    let buffer_fluid = ReservoirFluid::new(&buffer_names, eos, T, P, &buffer_z)?;

    let target = mercury_mole_fraction.ln();
    let f_low =
        sulfide_limit_at(&measure_fluid, &buffer_fluid, low, &settings, measured)?.ln() - target;
    let f_high =
        sulfide_limit_at(&measure_fluid, &buffer_fluid, high, &settings, measured)?.ln() - target;
    if f_low > 0.0 || f_high < 0.0 {
        return Ok(ReservoirMercurySaturationTemperatureResult {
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
        if sulfide_limit_at(&measure_fluid, &buffer_fluid, mid, &settings, measured)?.ln() - target
            < 0.0
        {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(ReservoirMercurySaturationTemperatureResult {
        temperature: Some(kelvins(0.5 * (lo + hi))),
        warnings,
    })
}
