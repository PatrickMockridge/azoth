//! `eos.bubble_temperature_no_der` - NeqSim's derivative-free bubble-point temperature.
//!
//! Spec: `specs/models/eos/bubble_temperature_no_der.toml`
//!
//! `BubblePointTemperatureNoDer` updates the temperature by
//! `T += 0.1 * T * (1 - ytotal)` rather than by a Newton step, and stops on the
//! class's asymmetric `Math.abs(ytotal) - 1 > 1e-9` test. Both are the class's own
//! route, not a cleaner one this port would have chosen; `eos.bubble_temperature`
//! names the base class and runs a different iteration.

use azoth_core::units::{Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::phase_boundary::{Incipient, WILSON_CONSTANT, check_composition};
use crate::pure_saturation_temperature::{pure_saturation_temperature, saturated_root_states};
use crate::results::BubbleTemperatureNoDerResult;
use crate::saturation_variant::{evaluate, normalise, wilson_k};
use crate::{DEFAULT_START_TEMPERATURE, algorithm_of, model_gen};

/// The class's inner K-loop tolerance (`|x - xold| > 1e-4`).
const INNER_TOLERANCE: f64 = 1.0e-4;
/// The class's inner-loop cap. NeqSim's do-while has no explicit count; this is the
/// port's bound, and a K loop that cannot settle is reported rather than run forever.
const INNER_MAX_ITERATIONS: u32 = 100;
/// The class's temperature-step stopping threshold.
const TEMPERATURE_TOLERANCE: f64 = 1.0e-8;
/// The class's supercritical flag threshold.
const SUPERCRITICAL_RESIDUAL: f64 = 1.0e-5;
/// The class's "K-values have collapsed" threshold.
const COLLAPSED_K: f64 = 1.0e-3;

struct MixtureAnswer {
    temperature: f64,
    incipient: Vec<f64>,
    k: Vec<f64>,
    z_liquid: f64,
    z_vapour: f64,
    ytotal: f64,
    ktot: f64,
    iterations: u32,
}

/// The bubble-point temperature of a mixture.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `P` is not positive or the mixture has no bubble
///   point at this pressure.
/// * [`AzothError::InvalidInput`] if `x` is not a composition.
/// * [`AzothError::SolverNotConverged`] if the inner K loop does not settle.
pub fn bubble_temperature_no_der(
    mixture: &Mixture,
    p: Pressure,
    x: &[f64],
) -> Result<BubbleTemperatureNoDerResult> {
    let spec = &model_gen::BUBBLE_TEMPERATURE_NO_DER_SPEC;
    let algorithm = algorithm_of(spec)?;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| (quantity == "P").then_some(p.value),
        &mut warnings,
    )?;

    let n = mixture.len();
    if n == 1 {
        let t = pure_saturation_temperature(mixture, p, algorithm)?;
        let (liquid, vapour) = saturated_root_states(mixture, kelvins(t), p)?;
        let min_t_over_tc = t / mixture.components()[0].tc.value;
        apply_checks(
            spec.derived_checks(),
            |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
            &mut warnings,
        )?;
        return Ok(BubbleTemperatureNoDerResult {
            temperature: kelvins(t),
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
    let initial = algorithm
        .initial_temperature
        .unwrap_or(DEFAULT_START_TEMPERATURE);
    let mut answer = solve_mixture(mixture, p, x, algorithm, initial)?;
    let mut supercritical = (answer.ytotal - 1.0).abs() >= SUPERCRITICAL_RESIDUAL
        || (answer.ktot < COLLAPSED_K && n > 1);

    // The class's one bounded Wilson restart: a collapsed K set is not a bubble point,
    // so it re-runs once from its Wilson estimate and never restarts again.
    if supercritical && answer.ktot < COLLAPSED_K {
        if let Some(guess) = wilson_bubble_temperature(mixture, p, x) {
            if guess.is_finite() && guess > 0.0 {
                answer = solve_mixture(mixture, p, x, algorithm, guess)?;
                supercritical = (answer.ytotal - 1.0).abs() >= SUPERCRITICAL_RESIDUAL
                    || (answer.ktot < COLLAPSED_K && n > 1);
            }
        }
    }

    let min_t_over_tc = mixture
        .components()
        .iter()
        .map(|c| answer.temperature / c.tc.value)
        .fold(f64::INFINITY, f64::min);
    apply_checks(
        spec.derived_checks(),
        |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
        &mut warnings,
    )?;

    Ok(BubbleTemperatureNoDerResult {
        temperature: kelvins(answer.temperature),
        incipient: answer.incipient,
        k: answer.k,
        z_liquid: answer.z_liquid,
        z_vapour: answer.z_vapour,
        min_t_over_tc,
        supercritical,
        iterations: answer.iterations,
        residual: (answer.ytotal - 1.0).abs(),
        warnings,
    })
}

fn solve_mixture(
    mixture: &Mixture,
    p: Pressure,
    x: &[f64],
    algorithm: &azoth_core::spec::ModelAlgorithm,
    initial_temperature: f64,
) -> Result<MixtureAnswer> {
    let n = mixture.len();
    let mut t = initial_temperature;
    let mut other = x
        .iter()
        .zip(wilson_k(mixture, kelvins(t), p))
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
    let mut ytotal = 1.0;
    let mut ktot = 0.0;
    let mut last_k = vec![0.0; n];
    loop {
        iterations += 1;
        if iterations > algorithm.max_iterations {
            break;
        }
        // The class normalises the incipient composition at the top of the outer pass
        // and then runs the K loop at that state.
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
            let evaluation = evaluate(mixture, kelvins(t), p, x, &trial, Incipient::Vapour)?;
            last_k = evaluation.k;
            raw = x
                .iter()
                .zip(&last_k)
                .map(|(xi, k)| xi * k)
                .collect::<Vec<f64>>();
            let change = raw
                .iter()
                .zip(&trial)
                .map(|(a, b)| (a - b).abs())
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

        let clamped = ytotal.clamp(0.8, 1.2);
        let old_t = t;
        t += 0.1 * t * (1.0 - clamped);
        if !t.is_finite() || t <= 0.0 {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: (ytotal - 1.0).abs(),
                tolerance: algorithm.tolerance,
            });
        }
        let residual_test = ytotal.abs() - 1.0 > algorithm.tolerance;
        let step_test = (t - old_t).abs() / old_t > TEMPERATURE_TOLERANCE;
        if !((residual_test || step_test) && iterations < algorithm.max_iterations) {
            break;
        }
    }

    let mut incipient = other;
    if !normalise(&mut incipient) {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    }
    let final_state = evaluate(mixture, kelvins(t), p, x, &incipient, Incipient::Vapour)?;
    Ok(MixtureAnswer {
        temperature: t,
        incipient,
        k: final_state.k,
        z_liquid: final_state.liquid.z,
        z_vapour: final_state.vapour.z,
        ytotal,
        ktot,
        iterations,
    })
}

/// Wilson's bubble-point temperature estimate, used only for the class's one restart.
fn wilson_bubble_temperature(mixture: &Mixture, p: Pressure, x: &[f64]) -> Option<f64> {
    let components = mixture.components();
    let lower = components
        .iter()
        .map(|c| c.tc.value)
        .fold(f64::INFINITY, f64::min)
        * 0.2;
    let upper = components
        .iter()
        .map(|c| c.tc.value)
        .fold(f64::NEG_INFINITY, f64::max);
    let residual = |t: f64| -> f64 {
        let sum: f64 = components
            .iter()
            .zip(x)
            .map(|(c, xi)| {
                let k = (c.pc.value / p.value)
                    * (WILSON_CONSTANT * (1.0 + c.omega) * (1.0 - c.tc.value / t)).exp();
                xi * k
            })
            .sum();
        sum - 1.0
    };
    let mut lo = lower;
    let mut hi = upper;
    let mut f_lo = residual(lo);
    let f_hi = residual(hi);
    if !f_lo.is_finite() || !f_hi.is_finite() || f_lo * f_hi > 0.0 {
        return None;
    }
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        let f_mid = residual(mid);
        if f_mid == 0.0 || (hi - lo) / mid.abs() <= 1.0e-10 {
            return Some(mid);
        }
        if f_lo * f_mid <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
            f_lo = f_mid;
        }
    }
    Some(0.5 * (lo + hi))
}
