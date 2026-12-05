//! `eos.bubble_pressure_der` - NeqSim's derivative bubble-point pressure.
//!
//! Spec: `specs/models/eos/bubble_pressure_der.toml`
//!
//! `BubblePointPressureFlashDer` Newtons the pressure with
//! `deriv = sum x K (dln phi_liq/dP - dln phi_vap/dP)`. When that fails - a non-finite
//! or non-positive step, a step past five times the old pressure, or a final residual
//! that misses - the class calls its `runBaseFlash`, which runs
//! `BubblePointPressureFlash` from the caller's pressure and takes that result's
//! supercritical flag. The recursive guards this port used to model were replaced
//! upstream by that fallback (PR #5474, closing #5468) at the pin.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, Warning, apply_checks};

use crate::bubble_pressure::bubble_pressure;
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
/// The class's outer residual threshold, and the final test that routes to the base
/// flash.
const RESIDUAL_TOLERANCE: f64 = 1.0e-7;
/// `BubblePointPressureFlash`'s final residual test, which sets its supercritical flag.
const BASE_RESIDUAL_TOLERANCE: f64 = 1.0e-4;
/// The class's "K-values have collapsed" threshold.
const COLLAPSED_K: f64 = 1.0e-3;

/// The bubble-point pressure of a mixture.
///
/// `initial_pressure` is the state the class's own system is in when `run()` starts;
/// the class reads `system.getPressure()`, and a model has no system.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` is not positive or there is no bubble point.
/// * [`AzothError::InvalidInput`] if `x` is not a composition, or `initial_pressure` is
///   not positive.
/// * [`AzothError::SolverNotConverged`] if both the derivative Newton and the base flash
///   the class falls back to fail.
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
        return base_flash(mixture, t, x, warnings);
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
        let mut trial = other.clone();
        if !normalise(&mut trial) {
            return base_flash(mixture, t, x, warnings);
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
                return base_flash(mixture, t, x, warnings);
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
            return base_flash(mixture, t, x, warnings);
        }

        let old_p = p;
        p -= (ytotal - 1.0) / deriv;
        // The class's guard: a non-finite, non-positive or five-times step is the
        // fallback to `BubblePointPressureFlash`, not a restart.
        if !p.is_finite() || p <= 0.0 || p > 5.0 * old_p {
            return base_flash(mixture, t, x, warnings);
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
        return base_flash(mixture, t, x, warnings);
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
    // The class's final tests: a residual that misses, a non-finite vapour sum or a
    // collapsed K cancels the derivative answer and runs the base flash.
    if !ytotal.is_finite()
        || (ytotal - 1.0).abs() > RESIDUAL_TOLERANCE
        || (ktot < COLLAPSED_K && n > 1)
    {
        return base_flash(mixture, t, x, warnings);
    }

    Ok(BubblePressureDerResult {
        pressure: pascals(p),
        incipient: result_incipient,
        k: final_state.k,
        z_liquid: final_state.liquid.z,
        z_vapour: final_state.vapour.z,
        min_t_over_tc,
        // The derivative route leaves the class's flag false; a flagged state comes from
        // the base flash this function falls back to.
        supercritical: false,
        iterations,
        residual: (ytotal - 1.0).abs(),
        warnings,
    })
}

/// `runBaseFlash`: run `BubblePointPressureFlash` and take its state.
///
/// The Java resets the system to the caller's start pressure first; azoth's base port
/// brackets its own pressure, and the probe shows the same answer from a 1-bar and a
/// 50-bar start, so the start is not carried. The base class has no supercritical output
/// in this tree, so the flag is derived from the tests it sets it by: an invalid
/// pressure, a final residual above `1e-4`, or a collapsed K with more than one
/// component. The unmodelled `compositionChange` arm is stated in the spec.
fn base_flash(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    x: &[f64],
    warnings: Vec<Warning>,
) -> Result<BubblePressureDerResult> {
    let base = bubble_pressure(mixture, t, x)?;
    let ktot: f64 = base.k.iter().map(|k| (k - 1.0).abs()).sum();
    let supercritical = !base.pressure.value.is_finite()
        || base.pressure.value <= 0.0
        || base.residual > BASE_RESIDUAL_TOLERANCE
        || (ktot < COLLAPSED_K && base.k.len() > 1);
    let mut merged = warnings;
    for warning in base.warnings {
        if !merged.iter().any(|seen| seen.code == warning.code) {
            merged.push(warning);
        }
    }
    Ok(BubblePressureDerResult {
        pressure: base.pressure,
        incipient: base.incipient,
        k: base.k,
        z_liquid: base.z_liquid,
        z_vapour: base.z_vapour,
        min_t_over_tc: base.min_t_over_tc,
        supercritical,
        iterations: base.iterations,
        residual: base.residual,
        warnings: merged,
    })
}
