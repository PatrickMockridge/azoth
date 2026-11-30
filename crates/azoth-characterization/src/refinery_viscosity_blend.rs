//! `characterization.refinery_viscosity_blend` - a refinery mass blend's Refutas viscosity.
//!
//! Spec: `specs/models/characterization/refinery_viscosity_blend.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! Each source's kinematic viscosity is transformed to a Refutas blending number, the numbers
//! are mixed by mass fraction, and the analytical inverse gives the blend viscosity. The blend
//! number is clamped to the contributors' interval, which absorbs the summation roundoff that
//! would otherwise cross a source bound.

use azoth_core::units::{DiffusionCoefficient, Mass, ThermodynamicTemperature};
use azoth_core::{AzothError, Result};

use crate::refinery::{kinematic_viscosity, normalised_masses, viscosity_blending_number};
use crate::results::{RefinerySourceBlendingNumber, RefineryViscosityBlendResult};

/// One source of a refinery viscosity blend.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineryViscositySource {
    /// The source mass.
    pub mass: Mass,
    /// Its kinematic viscosity at the common temperature, unread when its mass is zero.
    pub kinematic_viscosity: Option<DiffusionCoefficient>,
}

/// A refinery mass blend's Refutas kinematic viscosity.
///
/// # Errors
/// `InvalidInput` if the sources are empty, a mass is negative or the total is not positive,
/// the temperature is not finite, a positive-mass source states no viscosity, or a viscosity
/// or the inverse result is outside the Refutas domain.
pub fn refinery_viscosity_blend(
    sources: &[RefineryViscositySource],
    temperature: ThermodynamicTemperature,
) -> Result<RefineryViscosityBlendResult> {
    if !temperature.value.is_finite() {
        return Err(AzothError::invalid_input(
            "temperature",
            "the common viscosity temperature must be finite",
        ));
    }
    let masses: Vec<f64> = sources.iter().map(|source| source.mass.value).collect();
    let (_, weights) = normalised_masses(&masses)?;

    let mut source_numbers = Vec::with_capacity(sources.len());
    let mut blend_number = 0.0;
    let mut minimum = f64::INFINITY;
    let mut maximum = f64::NEG_INFINITY;
    for (index, (weight, source)) in weights.iter().zip(sources).enumerate() {
        if !(*weight > 0.0) {
            source_numbers.push(RefinerySourceBlendingNumber {
                source_index: index as f64,
                blending_number: None,
            });
            continue;
        }
        let viscosity = source.kinematic_viscosity.ok_or_else(|| {
            AzothError::invalid_input(
                format!("sources[{index}].kinematic_viscosity"),
                "a positive-mass source needs its kinematic viscosity",
            )
        })?;
        let number = viscosity_blending_number(viscosity)?;
        source_numbers.push(RefinerySourceBlendingNumber {
            source_index: index as f64,
            blending_number: Some(number),
        });
        blend_number += weight * number;
        minimum = minimum.min(number);
        maximum = maximum.max(number);
    }
    if !blend_number.is_finite() {
        return Err(AzothError::invalid_input(
            "viscosity_blending_number",
            "the blend viscosity number must be finite and bounded",
        ));
    }
    // The contributors' convex combination can cross a bound by roundoff, especially when all
    // source viscosities are equal; the class clamps it back.
    blend_number = minimum.max(blend_number.min(maximum));
    let viscosity = kinematic_viscosity(blend_number)?;

    Ok(RefineryViscosityBlendResult {
        mass_fraction: weights,
        source_blending_numbers: source_numbers,
        viscosity_blending_number: blend_number,
        kinematic_viscosity: viscosity,
        warnings: Vec::new(),
    })
}
