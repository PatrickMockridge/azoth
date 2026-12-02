//! `eos.dew_temperature_der` - NeqSim's derivative dew-point temperature.
//!
//! Spec: `specs/models/eos/dew_temperature_der.toml`
//!
//! `DewPointTemperatureFlashDer` relaxes the temperature for its first five passes and
//! then Newtons it with `dfdT = +sum (z/K)(dln phi_vap/dT - dln phi_liq/dT)`. The
//! class's accumulator is `dfdT -= (z/K)(getdfugdt(liq) - getdfugdt(vap))`, with phase
//! 1 the liquid, so the sign is the positive one.

use azoth_core::units::{Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::phase_boundary::{Incipient, check_composition};
use crate::pure_saturation_temperature::{pure_saturation_temperature, saturated_root_states};
use crate::results::DewTemperatureDerResult;
use crate::saturation_variant::{evaluate, normalise, pair_derivatives, wilson_k};
use crate::{DEFAULT_START_TEMPERATURE, algorithm_of, model_gen};

/// The class's inner K-loop tolerance (`|x - xold| > 1e-6`).
const INNER_TOLERANCE: f64 = 1.0e-6;
/// The port's inner-loop bound.
const INNER_MAX_ITERATIONS: u32 = 100;
/// The class's temperature-step stopping threshold.
const TEMPERATURE_TOLERANCE: f64 = 1.0e-4;
/// The class's dew-residual stopping threshold.
const DEW_RESIDUAL: f64 = 1.0e-6;
/// The class's supercritical flag threshold.
const SUPERCRITICAL_RESIDUAL: f64 = 1.0e-5;
/// The class's "K-values have collapsed" threshold.
const COLLAPSED_K: f64 = 1.0e-3;

/// The dew-point temperature of a mixture.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `P` is not positive or the mixture has no dew point.
/// * [`AzothError::InvalidInput`] if `y` is not a composition.
/// * [`AzothError::SolverNotConverged`] if the inner K loop or the temperature update
///   fails numerically.
pub fn dew_temperature_der(
    mixture: &Mixture,
    p: Pressure,
    y: &[f64],
) -> Result<DewTemperatureDerResult> {
    let spec = &model_gen::DEW_TEMPERATURE_DER_SPEC;
    let algorithm = algorithm_of(spec)?;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| (quantity == "P").then_some(p.value),
        &mut warnings,
    )?;

    let n = mixture.len();
    if n == 1 {
        if p.value >= mixture.components()[0].pc.value {
            return Err(AzothError::out_of_range(
                "P",
                p.value,
                "the dew-point temperature of a pure component is its saturation temperature, \
                 and at or above the critical pressure there is none - NeqSim throws the \
                 same `System is supercritical`",
            ));
        }
        let t = pure_saturation_temperature(mixture, p, algorithm)?;
        let (liquid, vapour) = saturated_root_states(mixture, kelvins(t), p)?;
        let min_t_over_tc = t / mixture.components()[0].tc.value;
        apply_checks(
            spec.derived_checks(),
            |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
            &mut warnings,
        )?;
        return Ok(DewTemperatureDerResult {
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

    check_composition(y, n, "y")?;
    let initial = algorithm
        .initial_temperature
        .unwrap_or(DEFAULT_START_TEMPERATURE);
    let mut t = initial;
    let mut incipient = y
        .iter()
        .zip(wilson_k(mixture, kelvins(t), p))
        .map(|(yi, k)| yi / k)
        .collect::<Vec<f64>>();
    if !normalise(&mut incipient) {
        return Err(AzothError::SolverNotConverged {
            iterations: 0,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    }

    let mut iterations = 0u32;
    let mut xtotal = 1.0;
    let mut ktot = 0.0;
    let mut last_k = vec![0.0; n];
    loop {
        iterations += 1;
        if iterations > algorithm.max_iterations {
            break;
        }
        let old_t = t;

        // The class computes its residual and derivative at the state it already holds.
        let mut trial = incipient.clone();
        if !normalise(&mut trial) {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: f64::NAN,
                tolerance: algorithm.tolerance,
            });
        }
        let evaluation = evaluate(mixture, kelvins(t), p, y, &trial, Incipient::Liquid)?;
        last_k = evaluation.k;
        xtotal = y.iter().zip(&last_k).map(|(yi, k)| yi / k).sum::<f64>();
        let f = xtotal - 1.0;

        let derivatives = pair_derivatives(mixture, kelvins(t), p, y, &trial, Incipient::Liquid)?;
        let dfdt: f64 = y
            .iter()
            .zip(&last_k)
            .zip(
                derivatives
                    .vapour
                    .d_ln_phi_dt
                    .iter()
                    .zip(&derivatives.liquid.d_ln_phi_dt),
            )
            .map(|((yi, k), (vap, liq))| (yi / k) * (vap - liq))
            .sum();

        if iterations < 5 {
            t += f64::from(iterations) / (f64::from(iterations) + 100.0) * (xtotal * t - t);
        } else {
            if !dfdt.is_finite() || dfdt == 0.0 {
                return Err(AzothError::SolverNotConverged {
                    iterations,
                    residual: f.abs(),
                    tolerance: algorithm.tolerance,
                });
            }
            t -= f64::from(iterations) / (10.0 + f64::from(iterations)) * f / dfdt;
        }
        if !t.is_finite() || t <= 0.0 {
            return Err(AzothError::SolverNotConverged {
                iterations,
                residual: f.abs(),
                tolerance: algorithm.tolerance,
            });
        }

        // The K loop at the updated temperature, holding the composition it started from.
        let mut next = trial;
        for _ in 0..INNER_MAX_ITERATIONS {
            let inner = evaluate(mixture, kelvins(t), p, y, &next, Incipient::Liquid)?;
            last_k = inner.k;
            let raw = y
                .iter()
                .zip(&last_k)
                .map(|(yi, k)| yi / k)
                .collect::<Vec<f64>>();
            let change = raw
                .iter()
                .zip(&next)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            next = raw;
            if !normalise(&mut next) {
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
        incipient = next;
        xtotal = y.iter().zip(&last_k).map(|(yi, k)| yi / k).sum::<f64>();
        ktot = last_k.iter().map(|k| (k - 1.0).abs()).sum();

        let residual_test = (xtotal - 1.0).abs() > DEW_RESIDUAL;
        let step_test = (t - old_t).abs() / old_t > TEMPERATURE_TOLERANCE;
        if !(((residual_test || step_test) || iterations < 3)
            && iterations < algorithm.max_iterations)
        {
            break;
        }
    }

    let mut result_incipient = incipient;
    if !normalise(&mut result_incipient) {
        return Err(AzothError::SolverNotConverged {
            iterations,
            residual: f64::NAN,
            tolerance: algorithm.tolerance,
        });
    }
    let final_state = evaluate(
        mixture,
        kelvins(t),
        p,
        y,
        &result_incipient,
        Incipient::Liquid,
    )?;
    let min_t_over_tc = mixture
        .components()
        .iter()
        .map(|c| t / c.tc.value)
        .fold(f64::INFINITY, f64::min);
    apply_checks(
        spec.derived_checks(),
        |quantity| (quantity == "min_t_over_tc").then_some(min_t_over_tc),
        &mut warnings,
    )?;
    let supercritical =
        (xtotal - 1.0).abs() > SUPERCRITICAL_RESIDUAL || (ktot < COLLAPSED_K && n > 1);

    Ok(DewTemperatureDerResult {
        temperature: kelvins(t),
        incipient: result_incipient,
        k: final_state.k,
        z_liquid: final_state.liquid.z,
        z_vapour: final_state.vapour.z,
        min_t_over_tc,
        supercritical,
        iterations,
        residual: (xtotal - 1.0).abs(),
        warnings,
    })
}
