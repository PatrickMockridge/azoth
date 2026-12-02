//! `eos.bubble_pressure_der` - NeqSim's derivative bubble-point pressure.
//!
//! Spec: `specs/models/eos/bubble_pressure_der.toml`
//!
//! `BubblePointPressureFlashDer` Newtons the pressure with
//! `deriv = sum x K (dln phi_liq/dP - dln phi_vap/dP)`. Its restart guards call
//! `run()` recursively with no bound, so a state that would recurse forever here is a
//! `SolverNotConverged` after a counted number of restarts. The class's supercritical
//! flag is an output, not a refusal: the probe shows it returning a flagged state.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::phase_boundary::{Incipient, check_composition};
use crate::pure_saturation_pressure::pure_saturation_pressure;
use crate::pure_saturation_temperature::saturated_root_states;
use crate::results::BubblePressureDerResult;
use crate::saturation_variant::{evaluate, normalise, pair_derivatives, wilson_k};
use crate::{algorithm_of, model_gen};

/// The class's inner K-loop tolerance (`|x - xold|/xold > 1e-8`).
const INNER_TOLERANCE: f64 = 1.0e-8;
/// The port's inner-loop bound.
const INNER_MAX_ITERATIONS: u32 = 100;
/// The class's outer pressure-step threshold.
const PRESSURE_TOLERANCE: f64 = 1.0e-6;
/// The class's outer residual threshold.
const RESIDUAL_TOLERANCE: f64 = 1.0e-7;
/// The class's supercritical flag threshold.
const SUPERCRITICAL_RESIDUAL: f64 = 1.0e-4;
/// The class's "K-values have collapsed" threshold.
const COLLAPSED_K: f64 = 1.0e-3;
/// How many times the class's unbounded restart may fire before the port reports.
const MAX_RESTARTS: u32 = 20;

/// The bubble-point pressure of a mixture.
///
/// `initial_pressure` is the state the class's own system is in when `run()` starts;
/// the class reads `system.getPressure()`, and a model has no system.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` is not positive or there is no bubble point.
/// * [`AzothError::InvalidInput`] if `x` is not a composition, or `initial_pressure` is
///   not positive.
/// * [`AzothError::SolverNotConverged`] if the K loop, the pressure Newton or the
///   restart bound fails.
pub fn bubble_pressure_der(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    x: &[f64],
    initial_pressure: Pressure,
) -> Result<BubblePressureDerResult> {
    let spec = &model_gen::BUBBLE_PRESSURE_DER_SPEC;
    let algorithm = algorithm_of(spec)?;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "initial_pressure" => Some(initial_pressure.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = mixture.len();
    if n == 1 {
        let p_sat = pure_saturation_pressure(mixture, t, algorithm)?;
        let (liquid, vapour) = saturated_root_states(mixture, t, pascals(p_sat))?;
        let min_t_over_tc = t.value / mixture.components()[0].tc.value;
        apply_checks(
            spec.derived_checks(),
            |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
            &mut warnings,
        )?;
        return Ok(BubblePressureDerResult {
            pressure: pascals(p_sat),
            incipient: vec![1.0],
            k: vec![1.0],
            z_liquid: liquid.z,
            z_vapour: vapour.z,
            min_t_over_tc,
            supercritical: false,
            iterations: 0,
            residual: 0.0,
            warnings,
        });
    }

    check_composition(x, n, "x")?;
    if !initial_pressure.value.is_finite() || initial_pressure.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "initial_pressure",
            format!(
                "the bubble-pressure Newton starts from the system's pressure, and \
                 {} Pa is not a state",
                initial_pressure.value
            ),
        ));
    }

    let mut p = initial_pressure.value;
    let mut other = x
        .iter()
        .zip(wilson_k(mixture, t, pascals(p)))
        .map(|(xi, k)| xi * k)
        .collect::<Vec<f64>>();
    if !normalise(&mut other) {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    }

    let mut iterations = 0u32;
    let mut restarts = 0u32;
    let mut ytotal = 1.0;
    let mut ktot = 0.0;
    let mut last_k = vec![0.0; n];
    loop {
        iterations += 1;
        if iterations > algorithm.max_iterations {
            break;
        }
        let mut trial = other.clone();
        if !normalise(&mut trial) {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: f64::NAN,
                tolerance: algorithm.tolerance,
            });
        }
        let mut raw = trial.clone();
        for _ in 0..INNER_MAX_ITERATIONS {
            let evaluation = evaluate(
                mixture,
                kelvins(t.value),
                pascals(p),
                x,
                &trial,
                Incipient::Vapour,
            )?;
            last_k = evaluation.k;
            raw = x
                .iter()
                .zip(&last_k)
                .map(|(xi, k)| xi * k)
                .collect::<Vec<f64>>();
            let change = raw
                .iter()
                .zip(&trial)
                .map(|(a, b)| {
                    if b.abs() > 0.0 {
                        ((a - b) / b).abs()
                    } else {
                        (a - b).abs()
                    }
                })
                .fold(0.0, f64::max);
            trial = raw.clone();
            if !normalise(&mut trial) {
                return Err(AzothError::SolverNotConverged {
                    iterations,
                    residual: f64::NAN,
                    tolerance: algorithm.tolerance,
                });
            }
            if change <= INNER_TOLERANCE {
                break;
            }
        }
        other = trial;
        ytotal = raw.iter().sum();
        ktot = last_k.iter().map(|k| (k - 1.0).abs()).sum();

        let derivatives = pair_derivatives(
            mixture,
            kelvins(t.value),
            pascals(p),
            x,
            &other,
            Incipient::Vapour,
        )?;
        let deriv: f64 = x
            .iter()
            .zip(&last_k)
            .zip(
                derivatives
                    .liquid
                    .d_ln_phi_dp
                    .iter()
                    .zip(&derivatives.vapour.d_ln_phi_dp),
            )
            .map(|((xi, k), (liq, vap))| xi * k * (liq - vap))
            .sum();
        if !deriv.is_finite() || deriv == 0.0 {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: (ytotal - 1.0).abs(),
                tolerance: algorithm.tolerance,
            });
        }

        let old_p = p;
        p -= (ytotal - 1.0) / deriv;
        if !p.is_finite() {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: (ytotal - 1.0).abs(),
                tolerance: algorithm.tolerance,
            });
        }
        // The class's guards: halve the old pressure below zero, cap at five times it
        // above, and re-enter `run()` recursively. The re-entry is counted here.
        if p <= 0.0 || p > 5.0 * old_p {
            restarts += 1;
            if restarts > MAX_RESTARTS {
                return Err(AzothError::SolverNotConverged {
                    iterations,
                    residual: (ytotal - 1.0).abs(),
                    tolerance: algorithm.tolerance,
                });
            }
            p = if p <= 0.0 { old_p / 2.0 } else { old_p * 5.0 };
            other = x
                .iter()
                .zip(wilson_k(mixture, kelvins(t.value), pascals(p)))
                .map(|(xi, k)| xi * k)
                .collect::<Vec<f64>>();
            if !normalise(&mut other) {
                return Err(AzothError::SolverNotConverged {
                    iterations,
                    residual: f64::NAN,
                    tolerance: algorithm.tolerance,
                });
            }
            continue;
        }

        let clamped = ytotal.clamp(0.5, 1.5);
        let residual_test = (clamped - 1.0).abs() > RESIDUAL_TOLERANCE;
        let step_test = (old_p - p).abs() / old_p > PRESSURE_TOLERANCE;
        if !(((residual_test || step_test) && iterations < algorithm.max_iterations)
            || iterations < 5)
        {
            break;
        }
    }

    let mut result_incipient = other;
    if !normalise(&mut result_incipient) {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    }
    let final_state = evaluate(
        mixture,
        kelvins(t.value),
        pascals(p),
        x,
        &result_incipient,
        Incipient::Vapour,
    )?;
    let min_t_over_tc = mixture
        .components()
        .iter()
        .map(|c| t.value / c.tc.value)
        .fold(f64::INFINITY, f64::min);
    apply_checks(
        spec.derived_checks(),
        |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
        &mut warnings,
    )?;
    let clamped = ytotal.clamp(0.5, 1.5);
    let supercritical =
        (clamped - 1.0).abs() > SUPERCRITICAL_RESIDUAL || (ktot < COLLAPSED_K && n > 1);

    Ok(BubblePressureDerResult {
        pressure: pascals(p),
        incipient: result_incipient,
        k: final_state.k,
        z_liquid: final_state.liquid.z,
        z_vapour: final_state.vapour.z,
        min_t_over_tc,
        supercritical,
        iterations,
        residual: (ytotal - 1.0).abs(),
        warnings,
    })
}
