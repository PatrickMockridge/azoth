//! `eos.wax_fraction_curve` - the wax mass fraction swept over a temperature grid.
//!
//! Spec: `specs/models/eos/wax_fraction_curve.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! NeqSim's `WaxCurveCalculator`: one independent `TPmultiflashWAX` per grid point, walked
//! from the warmest to the coldest. A point the flash refuses is **missing, not zero**; the
//! grid appearance temperature is the linear `1e-8` crossing between two successful adjacent
//! points, and the monotonicity pass is a running maximum that resets at a missing point.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::{WaxCurvePoint, WaxFractionCurveResult};

/// The numerical wax threshold, mass fraction of the whole fluid.
const WAX_MASS_TOLERANCE: f64 = 1.0e-8;
/// The class's steps: the smallest grid step, in K, and the largest point count.
const MIN_STEP: f64 = 0.1;
const MAX_INTERVALS: f64 = 10_000.0;

/// The wax fraction against temperature at a pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `temperature_start` is not positive, the end not above
///   it, the step not positive, the grid over 10,001 points, `z` is not a composition, or
///   the model name is not one of the four.
/// * [`AzothError::OutOfRange`] if `P` is not positive.
#[allow(clippy::too_many_arguments)] // the signature is the spec's declared inputs
pub fn wax_fraction_curve(
    mixture: &Mixture,
    p: Pressure,
    temperature_start: ThermodynamicTemperature,
    temperature_end: ThermodynamicTemperature,
    temperature_step: ThermodynamicTemperature,
    monotonicity: bool,
    z: &[f64],
    wax_model: &str,
) -> Result<WaxFractionCurveResult> {
    let spec = &model_gen::WAX_FRACTION_CURVE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(p.value),
            "temperature_start" => Some(temperature_start.value),
            "temperature_end" => Some(temperature_end.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if z.len() != mixture.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a feed for {} components has {} entries",
                mixture.len(),
                z.len()
            ),
        ));
    }
    // A per-point flash refusal is a missing grid point, but a feed that is not a
    // composition is not a grid state at all: refusing it here keeps the answer from
    // being a grid of forty identical refusals under a field no caller named.
    if z.iter().any(|&value| !value.is_finite())
        || z.iter().any(|&value| value < 0.0)
        || (z.iter().sum::<f64>() - 1.0).abs() > 1.0e-09
    {
        return Err(AzothError::invalid_input(
            "z",
            "the feed is not a composition",
        ));
    }
    let start = temperature_start.value;
    let end = temperature_end.value;
    let step = temperature_step.value.max(MIN_STEP);
    if !(start.is_finite()
        && start > 0.0
        && end.is_finite()
        && end > start
        && temperature_step.value.is_finite()
        && temperature_step.value > 0.0)
        || (end - start) / step > MAX_INTERVALS
    {
        return Err(AzothError::invalid_input(
            "temperature_step",
            "the grid needs a positive start, an end above it, a positive step and at most 10,001 points",
        ));
    }
    // The same `ceil((end - start)/step) + 1` the class computes, with its at-least-two floor.
    let intervals = ((end - start) / step).ceil() as usize;
    let count = (intervals + 1).max(2);

    let mut points = Vec::with_capacity(count);
    let mut successful = 0u32;
    let mut failed = 0u32;
    for index in 0..count {
        let mut temperature = end - index as f64 * step;
        if temperature < start {
            temperature = start;
        }
        match crate::tp_multiflash_wax(mixture, kelvins(temperature), p, z, wax_model) {
            Ok(result) => {
                let raw = crate::wax_model::wax_mass_fraction(mixture, &result)?;
                successful += 1;
                points.push(WaxCurvePoint {
                    temperature: kelvins(temperature),
                    raw_wax_fraction: Some(raw),
                    wax_fraction: Some(raw),
                    failure: None,
                });
            }
            Err(error) => {
                failed += 1;
                points.push(WaxCurvePoint {
                    temperature: kelvins(temperature),
                    raw_wax_fraction: None,
                    wax_fraction: None,
                    failure: Some(error.to_string()),
                });
            }
        }
    }

    // The grid appearance temperature: the first 1e-8 crossing between two successful
    // adjacent points, scanning from the warmest. A missing point stops the scan, because a
    // failed warm trial can hide an earlier onset.
    let mut wax_appearance_temperature = None;
    for index in 0..points.len() {
        let Some(raw) = points[index].raw_wax_fraction else {
            break;
        };
        if raw > WAX_MASS_TOLERANCE {
            if index > 0 {
                if let Some(previous) = points[index - 1].raw_wax_fraction {
                    if previous <= WAX_MASS_TOLERANCE {
                        let below = points[index - 1].temperature.value;
                        let above = points[index].temperature.value;
                        let crossing = below
                            + (above - below) * (WAX_MASS_TOLERANCE - previous) / (raw - previous);
                        wax_appearance_temperature = Some(kelvins(crossing));
                    }
                }
            }
            break;
        }
    }

    let mut corrections = 0u32;
    if monotonicity {
        let mut maximum = 0.0;
        for point in &mut points {
            let Some(raw) = point.raw_wax_fraction else {
                maximum = 0.0;
                continue;
            };
            if raw < maximum {
                point.wax_fraction = Some(maximum);
                corrections += 1;
            } else {
                maximum = raw;
            }
        }
    }

    Ok(WaxFractionCurveResult {
        points,
        wax_appearance_temperature,
        successful_points: successful,
        failed_points: failed,
        monotonicity_corrections: corrections,
        warnings,
    })
}
