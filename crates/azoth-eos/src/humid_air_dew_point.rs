//! `eos.humid_air_dew_point` - the water dew point of moist air.
//!
//! The class's fixed-step Newton on the saturation-pressure curve: a 0.01 K centred
//! finite-difference derivative, a `|f/p_w| < 1e-6` relative test and a 50-step
//! ceiling. Spec: `specs/calcs/eos/humid_air_dew_point.toml`.

use azoth_core::units::{Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::humid_air_saturation::{CRITICAL_PRESSURE_PA, EPSILON, saturation_pressure_water};
use crate::results::HumidAirDewPointResult;
use crate::spec_gen;

/// The class's starting temperature, K.
const START_TEMPERATURE_K: f64 = 273.15;

/// The finite-difference step, K.
const DERIVATIVE_STEP_K: f64 = 0.01;

/// The relative convergence test.
const RELATIVE_TOLERANCE: f64 = 1.0e-6;

/// The class's iteration ceiling.
const MAX_ITERATIONS: u32 = 50;

/// The water dew-point temperature, K.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-positive humidity ratio or pressure, on a
///   water partial pressure above the critical pressure, or on an iterate that
///   leaves the saturation curve.
/// * [`AzothError::SolverNotConverged`] when the 50-step ceiling is reached; the
///   class would return its last iterate untested.
pub fn humid_air_dew_point(humidity_ratio: f64, p: Pressure) -> Result<HumidAirDewPointResult> {
    let spec = &spec_gen::HUMID_AIR_DEW_POINT_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "humidity_ratio" => Some(humidity_ratio),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let p_w = humidity_ratio * p.value / (EPSILON + humidity_ratio);
    if p_w > CRITICAL_PRESSURE_PA {
        return Err(AzothError::out_of_range(
            "humidity_ratio",
            humidity_ratio,
            "the water partial pressure is above the critical pressure, where no dew point exists",
        ));
    }

    let mut temperature = START_TEMPERATURE_K;
    let mut residual = f64::INFINITY;
    for _ in 0..MAX_ITERATIONS {
        let p_sat = saturation_pressure_water(temperature);
        if !p_sat.is_finite() || p_sat <= 0.0 {
            return Err(AzothError::out_of_range(
                "humidity_ratio",
                humidity_ratio,
                "the iteration left the saturation curve, where this state has no dew point",
            ));
        }
        let f = p_sat - p_w;
        residual = (f / p_w).abs();
        if residual < RELATIVE_TOLERANCE {
            return Ok(HumidAirDewPointResult {
                dew_point: kelvins(temperature),
                warnings,
            });
        }
        let derivative = (saturation_pressure_water(temperature + DERIVATIVE_STEP_K)
            - saturation_pressure_water(temperature - DERIVATIVE_STEP_K))
            / (2.0 * DERIVATIVE_STEP_K);
        temperature -= f / derivative;
    }

    Err(AzothError::SolverNotConverged {
        iterations: MAX_ITERATIONS,
        residual,
        tolerance: RELATIVE_TOLERANCE,
    })
}
