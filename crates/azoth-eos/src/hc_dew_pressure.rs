//! `eos.hc_dew_pressure` - NeqSim's `HCdewPointPressureFlash`.
//!
//! Spec: `specs/models/eos/hc_dew_pressure.toml`
//!
//! The class runs `DewPointPressureFlash`'s damped fixed point, retries once from
//! `WilsonSaturationEstimate.dewPressure` when the first run reports supercritical, and
//! restores the initial pressure when the retry is supercritical too. It is **not**
//! `eos.dew_pressure`: that id is the Newton on `ln P` in
//! [`crate::phase_boundary`], while the class's loop is the fixed-point update
//! `P <- P + damping (P/x_total - P)` with its own five supercritical conditions.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::cubic::Cubic;
use crate::mixture::{Mixture, RootSide};
use crate::model_gen;
use crate::pure_saturation_pressure::pure_saturation_pressure;
use crate::pure_saturation_temperature::saturated_root_states;
use crate::results::HcDewPressureResult;

/// `DewPointPressureFlash.run`'s loop cap.
const MAX_ITERATIONS: u32 = 5000;
/// `WilsonSaturationEstimate`'s trace cutoff.
const TRACE_MOLE_FRACTION: f64 = 1.0e-20;
/// `WilsonSaturationEstimate.phaseSum`'s coefficient.
const WILSON_COEFFICIENT: f64 = 5.373;

/// The HC dew pressure of a mixture at a temperature.
///
/// # Errors
/// * [`AzothError::OutOfRange`] for a pure component at or above its critical
///   temperature, and for a non-positive `T` or `initial_pressure`.
/// * [`AzothError::InvalidInput`] if `z` is not a composition.
pub fn hc_dew_pressure(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    z: &[f64],
    initial_pressure: Pressure,
) -> Result<HcDewPressureResult> {
    let spec = &model_gen::HC_DEW_PRESSURE_SPEC;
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
    crate::phase_boundary::check_composition(z, n, "z")?;
    if !initial_pressure.value.is_finite() || initial_pressure.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "initial_pressure",
            format!(
                "the flash starts from the system's pressure, and {} Pa is not a state",
                initial_pressure.value
            ),
        ));
    }

    if n == 1 {
        let tc = mixture.components()[0].tc.value;
        if t.value >= tc {
            return Err(AzothError::OutOfRange {
                field: "T".to_string(),
                value: t.value,
                detail: "No pure-component saturation pressure exists at or above the critical \
                         temperature"
                    .to_string(),
            });
        }
        let algorithm = crate::algorithm_of(&model_gen::PURE_SATURATION_SPEC)?;
        let p_sat = pure_saturation_pressure(mixture, t, algorithm)?;
        let (_liquid, _vapour) = saturated_root_states(mixture, t, pascals(p_sat))?;
        return Ok(HcDewPressureResult {
            pressure: pascals(p_sat),
            liquid_composition: vec![1.0],
            vapour_composition: vec![1.0],
            k: vec![1.0],
            supercritical: false,
            warnings,
        });
    }

    let first = dew_run(mixture, t, z, initial_pressure.value)?;
    let mut state = first.clone();
    if first.supercritical {
        let estimate = wilson_dew_pressure(mixture, t, z, first.pressure);
        if estimate.is_finite() && estimate > 0.0 {
            state = dew_run(mixture, t, z, estimate)?;
        }
    }

    if state.supercritical {
        // `HCdewPointPressureFlash.run` restores the initial pressure and calls `init(0)`,
        // which resets K to the Wilson values at that pressure and leaves both phase
        // compositions at the feed.
        let k = mixture
            .components()
            .iter()
            .map(|component| wilson_k(component, t.value, initial_pressure.value))
            .collect();
        Ok(HcDewPressureResult {
            pressure: initial_pressure,
            liquid_composition: z.to_vec(),
            vapour_composition: z.to_vec(),
            k,
            supercritical: true,
            warnings,
        })
    } else {
        Ok(HcDewPressureResult {
            pressure: pascals(state.pressure),
            liquid_composition: state.liquid,
            vapour_composition: state.vapour,
            k: state.k,
            supercritical: false,
            warnings,
        })
    }
}

/// `Component.init(0)`'s Wilson K at a pressure.
fn wilson_k(component: &crate::mixture::Component, t: f64, pressure: f64) -> f64 {
    component.pc.value / pressure
        * (WILSON_COEFFICIENT * (1.0 + component.omega) * (1.0 - component.tc.value / t)).exp()
}

#[derive(Debug, Clone)]
struct DewRun {
    pressure: f64,
    liquid: Vec<f64>,
    vapour: Vec<f64>,
    k: Vec<f64>,
    supercritical: bool,
}

/// `DewPointPressureFlash.run`'s damped fixed point, from a stated starting pressure.
///
/// Each run starts from `Component.init(0)`'s Wilson K at that pressure, not from a K the
/// previous run left.
fn dew_run(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    z: &[f64],
    start: f64,
) -> Result<DewRun> {
    let n = z.len();
    let cubic = matches!(mixture.cubic(), Cubic::Pr | Cubic::Srk);
    let mut pressure = start;
    // `Component.init(0)`'s Wilson start, at the pressure the run begins from.
    let mut k: Vec<f64> = mixture
        .components()
        .iter()
        .map(|component| wilson_k(component, t.value, start))
        .collect();
    let mut liquid_raw: Vec<f64> = (0..n).map(|i| z[i] / k[i]).collect();
    let mut xtotal: f64 = liquid_raw.iter().sum();
    let mut previous_k = k.clone();
    let mut composition_change = f64::NAN;
    let mut ktot = f64::NAN;
    let mut converged = false;

    for _ in 0..MAX_ITERATIONS {
        if xtotal <= 0.0 || !xtotal.is_finite() {
            return Ok(supercritical_run(pressure, liquid_raw, z, k));
        }
        let liquid = normalise(&liquid_raw);
        let Some(liquid) = liquid else {
            return Ok(supercritical_run(pressure, liquid_raw, z, k));
        };
        let reduced = mixture.reduced_parameters(t, pascals(pressure))?;
        let liquid_state = mixture.phase_state(&reduced, &liquid, RootSide::Liquid)?;
        let vapour_state = mixture.phase_state(&reduced, z, RootSide::Vapour)?;

        let old_pressure = pressure;
        ktot = 0.0;
        xtotal = 0.0;
        composition_change = 0.0;
        for i in 0..n {
            let new_k = (liquid_state.ln_phi[i] - vapour_state.ln_phi[i]).exp();
            if z[i] > 0.0 {
                let change = (new_k / previous_k[i] - 1.0).abs();
                if change > composition_change {
                    composition_change = change;
                }
            }
            k[i] = new_k;
            liquid_raw[i] = z[i] / new_k;
            xtotal += liquid_raw[i];
            ktot += (new_k - 1.0).abs();
        }
        previous_k.clone_from(&k);
        if !xtotal.is_finite() || xtotal <= 0.0 {
            return Ok(supercritical_run(pressure, liquid_raw, z, k));
        }
        let damping = if cubic && (xtotal - 1.0).abs() < 0.1 && composition_change < 0.1 {
            1.0
        } else {
            0.1
        };
        pressure = old_pressure + damping * (old_pressure / xtotal - old_pressure);
        if !pressure.is_finite() || pressure <= 0.0 {
            return Ok(supercritical_run(old_pressure, liquid_raw, z, k));
        }
        if (xtotal - 1.0).abs() <= 1.0e-10
            && (old_pressure - pressure).abs() / old_pressure <= 1.0e-9
            && composition_change <= 1.0e-8
        {
            converged = true;
            break;
        }
    }

    let supercritical = !converged
        || (xtotal - 1.0).abs() >= 1.0e-8
        || composition_change > 1.0e-7
        || composition_change.is_nan()
        || !ktot.is_finite()
        || (ktot < 1.0e-3 && n > 1);
    let liquid = normalise(&liquid_raw).unwrap_or_else(|| z.to_vec());
    Ok(DewRun {
        pressure,
        liquid,
        vapour: z.to_vec(),
        k,
        supercritical,
    })
}

fn supercritical_run(pressure: f64, liquid_raw: Vec<f64>, z: &[f64], k: Vec<f64>) -> DewRun {
    DewRun {
        pressure,
        liquid: normalise(&liquid_raw).unwrap_or_else(|| z.to_vec()),
        vapour: z.to_vec(),
        k,
        supercritical: true,
    }
}

/// `WilsonSaturationEstimate.dewPressure`: the reciprocal Wilson liquid sum at the
/// pressure the first run left.
fn wilson_dew_pressure(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    z: &[f64],
    pressure: f64,
) -> f64 {
    let mut sum = 0.0;
    for (i, component) in mixture.components().iter().enumerate() {
        if z[i] <= TRACE_MOLE_FRACTION {
            continue;
        }
        let k = component.pc.value / pressure
            * (WILSON_COEFFICIENT * (1.0 + component.omega) * (1.0 - component.tc.value / t.value))
                .exp();
        sum += z[i] / k;
    }
    if sum > 0.0 && sum.is_finite() {
        pressure / sum
    } else {
        f64::NAN
    }
}

/// A copy of a vector scaled to sum to one, or `None` when the sum is not positive.
fn normalise(values: &[f64]) -> Option<Vec<f64>> {
    let total: f64 = values.iter().sum();
    if total > 0.0 && total.is_finite() {
        Some(values.iter().map(|value| value / total).collect())
    } else {
        None
    }
}
