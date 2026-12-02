//! `eos.pt_phase_envelope_grid` - NeqSim's PT envelope by a beta grid.
//!
//! Spec: `specs/models/eos/pt_phase_envelope_grid.toml`
//!
//! `PTphaseEnvelopeNew3` fills a pressure/temperature grid with TP flashes, finds every
//! temperature where the vapour fraction crosses one on each isobar, refines it by five
//! bisections on `0.9999999`, and reports the highest pressure and temperature. NeqSim's
//! temperatures are Celsius; the model's inputs are kelvin, and the spec states the
//! conversion.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::phase_boundary::check_composition;
use crate::pt_flash::pt_flash;
use crate::results::{Phase, PtPhaseEnvelopeGridResult};

/// The class's refined target vapour fraction.
const TARGET_BETA: f64 = 0.999_999_9;
/// The class's bisection tolerance.
const BISECTION_TOLERANCE: f64 = 1.0e-8;
/// The class's five bisection steps.
const BISECTION_ITERATIONS: u32 = 5;

/// The PT envelope of a mixture on a user-given grid.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition, or a step is not positive
///   or a range is inverted.
#[allow(clippy::too_many_arguments)] // the six grid bounds are the spec's inputs
pub fn pt_phase_envelope_grid(
    mixture: &Mixture,
    z: &[f64],
    min_pressure: Pressure,
    max_pressure: Pressure,
    min_temperature: ThermodynamicTemperature,
    max_temperature: ThermodynamicTemperature,
    pressure_step: Pressure,
    temperature_step: ThermodynamicTemperature,
) -> Result<PtPhaseEnvelopeGridResult> {
    let spec = &model_gen::PT_PHASE_ENVELOPE_GRID_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "min_pressure" => Some(min_pressure.value),
            "max_pressure" => Some(max_pressure.value),
            "min_temperature" => Some(min_temperature.value),
            "max_temperature" => Some(max_temperature.value),
            "pressure_step" => Some(pressure_step.value),
            "temperature_step" => Some(temperature_step.value),
            _ => None,
        },
        &mut warnings,
    )?;
    check_composition(z, mixture.len(), "z")?;
    for (name, value) in [
        ("pressure_step", pressure_step.value),
        ("temperature_step", temperature_step.value),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(AzothError::invalid_input(
                name,
                format!("a grid step must be positive and finite; got {value}"),
            ));
        }
    }
    if max_pressure.value < min_pressure.value || max_temperature.value < min_temperature.value {
        return Err(AzothError::invalid_input(
            "range",
            "the grid's maximum must not be below its minimum",
        ));
    }

    let n_p = (((max_pressure.value - min_pressure.value) / pressure_step.value).round() as usize)
        .saturating_add(1);
    let n_t = (((max_temperature.value - min_temperature.value) / temperature_step.value).round()
        as usize)
        .saturating_add(1);
    if n_p == 0 || n_t == 0 {
        return Err(AzothError::invalid_input(
            "range",
            "the grid has no cells at these bounds and steps",
        ));
    }

    let mut flash_evaluations = 0u32;
    let mut beta_at = |p: f64, t: f64| -> f64 {
        flash_evaluations += 1;
        match pt_flash(mixture, kelvins(t), pascals(p), z) {
            // The class's `getBeta()` is the single phase's own beta - one - whatever
            // the phase is; only a two-phase flash carries the vapour fraction.
            Ok(result) => match result.phase {
                Phase::TwoPhase => result.vapour_fraction.unwrap_or(f64::NAN),
                _ => 1.0,
            },
            Err(_) => f64::NAN,
        }
    };

    let pressure = |i: usize| min_pressure.value + pressure_step.value * i as f64;
    let temperature = |j: usize| min_temperature.value + temperature_step.value * j as f64;

    let mut betta = vec![vec![f64::NAN; n_p]; n_t];
    for (j, row) in betta.iter_mut().enumerate() {
        for (i, cell) in row.iter_mut().enumerate() {
            *cell = beta_at(pressure(i), temperature(j));
        }
    }

    let mut boundary_pressure = Vec::new();
    let mut boundary_temperature = Vec::new();
    let mut boundary_vapour_fraction = Vec::new();
    #[allow(clippy::needless_range_loop)] // the scan walks a column, not a row
    for i in 0..n_p {
        let p = pressure(i);
        for j in 1..n_t {
            let previous = betta[j - 1][i];
            let current = betta[j][i];
            if previous.is_nan() || current.is_nan() {
                continue;
            }
            let crosses = (previous >= 1.0 && current < 1.0) || (previous < 1.0 && current >= 1.0);
            if !crosses {
                continue;
            }
            let low = temperature(j - 1);
            let high = temperature(j);
            let Some(transition) = refine(&mut beta_at, p, low, high) else {
                continue;
            };
            let beta = beta_at(p, transition);
            boundary_pressure.push(p);
            boundary_temperature.push(transition);
            boundary_vapour_fraction.push(beta);
        }
    }

    let cricondenbar_pressure = boundary_pressure.iter().copied().fold(f64::NAN, f64::max);
    let cricondentherm_temperature = boundary_temperature
        .iter()
        .copied()
        .fold(f64::NAN, f64::max);

    Ok(PtPhaseEnvelopeGridResult {
        boundary_pressure,
        boundary_temperature,
        boundary_vapour_fraction,
        cricondenbar_pressure: pascals(cricondenbar_pressure),
        cricondentherm_temperature: kelvins(cricondentherm_temperature),
        flash_evaluations,
        warnings,
    })
}

/// The class's five-step bisection on `beta - 0.9999999`, or `None` where the bracket
/// has no sign change.
fn refine(beta_at: &mut impl FnMut(f64, f64) -> f64, p: f64, low: f64, high: f64) -> Option<f64> {
    let f_low = beta_at(p, low) - TARGET_BETA;
    let f_high = beta_at(p, high) - TARGET_BETA;
    if f_low.is_nan() || f_high.is_nan() || f_low * f_high > 0.0 {
        return None;
    }
    let mut lo = low;
    let mut hi = high;
    let mut f_lo = f_low;
    for _ in 0..BISECTION_ITERATIONS {
        let mid = 0.5 * (lo + hi);
        let f_mid = beta_at(p, mid) - TARGET_BETA;
        if f_mid.abs() < BISECTION_TOLERANCE {
            return Some(mid);
        }
        if f_mid.is_nan() {
            return None;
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
