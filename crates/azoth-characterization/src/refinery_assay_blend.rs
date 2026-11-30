//! `characterization.refinery_assay_blend` - a refinery mass blend's ideal-volume gravity.
//!
//! Spec: `specs/models/characterization/refinery_assay_blend.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! NeqSim's `RefineryAssayBlend` is a mass basis with ideal additive liquid volumes:
//! `SG = 1 / sum(w_i / SG_i)`. Sulfur and nitrogen are linear mass mixing. A zero-mass
//! source is retained in the fraction vector but its gravity and qualities are never read.

use azoth_core::units::{Mass, kilograms_per_cubic_meter};
use azoth_core::{AzothError, Result};

use crate::refinery::{
    WATER_DENSITY_60F_KG_M3, api_gravity, blend_specific_gravity, normalised_masses,
    require_mass_fraction, require_positive,
};
use crate::results::RefineryAssayBlendResult;

/// One source of a refinery blend.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineryBlendSource {
    /// The source mass.
    pub mass: Mass,
    /// Its whole-assay specific gravity, unread when its mass is zero.
    pub specific_gravity: Option<f64>,
    /// Its bulk sulfur mass fraction, required on every positive-mass source once any states it.
    pub sulfur_mass_fraction: Option<f64>,
    /// Its bulk nitrogen mass fraction.
    pub nitrogen_mass_fraction: Option<f64>,
}

/// A refinery mass blend's ideal-additive-volume gravity and linear qualities.
///
/// # Errors
/// `InvalidInput` if the sources are empty, a mass is negative or the total is not positive,
/// a positive-mass source states no positive gravity, a quality is outside `[0,1]`, a source
/// states one quality without the other, or a bulk quality falls outside `[0,1]`.
pub fn refinery_assay_blend(sources: &[RefineryBlendSource]) -> Result<RefineryAssayBlendResult> {
    let masses: Vec<f64> = sources.iter().map(|source| source.mass.value).collect();
    let (_, weights) = normalised_masses(&masses)?;
    let gravities: Vec<f64> = sources
        .iter()
        .map(|source| source.specific_gravity.unwrap_or(f64::NAN))
        .collect();
    let specific_gravity = blend_specific_gravity(&weights, &gravities)?;

    // A zero-mass source is not read. A positive-mass source that states one quality without
    // the other is a hole; one that states neither makes the bulk answer unanswerable.
    let mut qualities_available = true;
    let mut sulfur_total = 0.0;
    let mut nitrogen_total = 0.0;
    for (index, (weight, source)) in weights.iter().zip(sources).enumerate() {
        if !(*weight > 0.0) {
            continue;
        }
        match (source.sulfur_mass_fraction, source.nitrogen_mass_fraction) {
            (Some(sulfur), Some(nitrogen)) => {
                require_mass_fraction(sulfur, format!("sources[{index}].sulfur_mass_fraction"))?;
                require_mass_fraction(
                    nitrogen,
                    format!("sources[{index}].nitrogen_mass_fraction"),
                )?;
                sulfur_total += weight * sulfur;
                nitrogen_total += weight * nitrogen;
            }
            (None, None) => qualities_available = false,
            _ => {
                return Err(AzothError::invalid_input(
                    format!("sources[{index}]"),
                    "sulfur and nitrogen must be stated together",
                ));
            }
        }
    }
    if qualities_available {
        require_mass_fraction(sulfur_total, "sulfur_mass_fraction")?;
        require_mass_fraction(nitrogen_total, "nitrogen_mass_fraction")?;
    }

    let sulfur = qualities_available.then_some(sulfur_total);
    let nitrogen = qualities_available.then_some(nitrogen_total);
    let api = api_gravity(specific_gravity);
    if !api.is_finite() {
        return Err(AzothError::invalid_input(
            "api_gravity",
            format!("the blend API gravity is {api}"),
        ));
    }
    require_positive(specific_gravity * WATER_DENSITY_60F_KG_M3, "density")?;

    Ok(RefineryAssayBlendResult {
        mass_fraction: weights,
        specific_gravity,
        api_gravity: api,
        density: kilograms_per_cubic_meter(specific_gravity * WATER_DENSITY_60F_KG_M3),
        qualities_available,
        sulfur_mass_fraction: sulfur,
        nitrogen_mass_fraction: nitrogen,
        sulfur_mass_percent: sulfur.map(|value| 100.0 * value),
        nitrogen_mass_percent: nitrogen.map(|value| 100.0 * value),
        warnings: Vec::new(),
    })
}
