//! `characterization.refinery_blend_batch` - a normalized recipe scaled to a batch receipt.
//!
//! Spec: `specs/models/characterization/refinery_blend_batch.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! The receipt is bookkeeping: source masses, ideal additive volumes at 60 degF and the batch
//! gravity, closed to the requested totals. The optional unit cost is the class's
//! `fromOptimization` arm.

use azoth_core::units::{Mass, cubic_meters, kilograms};
use azoth_core::{AzothError, Result};

use crate::refinery::{
    FRACTION_CLOSURE_TOLERANCE, WATER_DENSITY_60F_KG_M3, blend_specific_gravity,
    require_non_negative, require_positive,
};
use crate::results::{RefineryBatchSourceReceipt, RefineryBlendBatchResult};

/// One source of a batch recipe.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineryBatchSource {
    /// The source's mass fraction, which must close on one with its neighbours.
    pub mass_fraction: f64,
    /// Its specific gravity, unread when its fraction is zero.
    pub specific_gravity: Option<f64>,
}

/// A normalized refinery recipe scaled to a batch receipt.
///
/// # Errors
/// `InvalidInput` if the total mass is not finite and positive, the sources are empty, a
/// fraction is negative or the row does not close on one, a positive-contribution source
/// states no positive gravity, a closure or gravity check fails, or the unit cost is not
/// finite and non-negative.
pub fn refinery_blend_batch(
    total_mass: Mass,
    sources: &[RefineryBatchSource],
    unit_cost_per_mass: Option<f64>,
) -> Result<RefineryBlendBatchResult> {
    let total = total_mass.value;
    if !total.is_finite() || !(total > 0.0) {
        return Err(AzothError::invalid_input(
            "total_mass",
            "the total blend mass must be finite and positive",
        ));
    }
    if sources.is_empty() {
        return Err(AzothError::invalid_input(
            "sources",
            "a batch of no sources has no receipt",
        ));
    }
    if let Some(cost) = unit_cost_per_mass {
        require_non_negative(cost, "unit_cost_per_mass")?;
    }

    let mut fraction_sum = 0.0;
    for (index, source) in sources.iter().enumerate() {
        let fraction = source.mass_fraction;
        if !fraction.is_finite() || fraction < 0.0 {
            return Err(AzothError::invalid_input(
                format!("sources[{index}].mass_fraction"),
                "source mass fractions must be finite and non-negative",
            ));
        }
        fraction_sum += fraction;
        if !fraction_sum.is_finite() {
            return Err(AzothError::invalid_input(
                "sources",
                "the source mass-fraction sum must be finite",
            ));
        }
    }
    if !(fraction_sum > 0.0) || (fraction_sum - 1.0).abs() > FRACTION_CLOSURE_TOLERANCE {
        return Err(AzothError::invalid_input(
            "sources",
            "source mass fractions must sum to one",
        ));
    }

    let weights: Vec<f64> = sources
        .iter()
        .map(|source| source.mass_fraction / fraction_sum)
        .collect();
    let gravities: Vec<f64> = sources
        .iter()
        .map(|source| source.specific_gravity.unwrap_or(f64::NAN))
        .collect();

    let mut receipts = Vec::with_capacity(sources.len());
    let mut resolved_total = 0.0;
    let mut total_volume = 0.0;
    for (index, (weight, source)) in weights.iter().zip(sources).enumerate() {
        let mass = total * weight;
        resolved_total += mass;
        let volume = if *weight > 0.0 {
            let gravity = source.specific_gravity.ok_or_else(|| {
                AzothError::invalid_input(
                    format!("sources[{index}].specific_gravity"),
                    "a positive-contribution source needs its specific gravity",
                )
            })?;
            require_positive(gravity, format!("sources[{index}].specific_gravity"))?;
            let volume = mass / (gravity * WATER_DENSITY_60F_KG_M3);
            require_positive(volume, format!("sources[{index}].additive_volume"))?;
            volume
        } else {
            0.0
        };
        total_volume += volume;
        receipts.push(RefineryBatchSourceReceipt {
            source_index: index as f64,
            mass_fraction: *weight,
            mass: kilograms(mass),
            specific_gravity: source.specific_gravity,
            additive_volume: cubic_meters(volume),
        });
    }

    let mass_tolerance = FRACTION_CLOSURE_TOLERANCE * total.max(1.0);
    if !resolved_total.is_finite() || (resolved_total - total).abs() > mass_tolerance {
        return Err(AzothError::invalid_input(
            "total_mass",
            "the blend source masses do not close to the requested total",
        ));
    }
    require_positive(total_volume, "total_additive_volume")?;

    let specific_gravity = total / (total_volume * WATER_DENSITY_60F_KG_M3);
    require_positive(specific_gravity, "specific_gravity")?;
    let assay_gravity = blend_specific_gravity(&weights, &gravities)?;
    let gravity_tolerance = FRACTION_CLOSURE_TOLERANCE * assay_gravity.abs().max(1.0);
    if (specific_gravity - assay_gravity).abs() > gravity_tolerance {
        return Err(AzothError::invalid_input(
            "specific_gravity",
            "the batch receipt specific gravity does not match the assay blend",
        ));
    }

    let total_cost = match unit_cost_per_mass {
        Some(cost) => {
            let total_cost = total * cost;
            require_non_negative(total_cost, "total_cost")?;
            Some(total_cost)
        }
        None => None,
    };

    Ok(RefineryBlendBatchResult {
        sources: receipts,
        total_additive_volume: cubic_meters(total_volume),
        specific_gravity,
        has_cost: unit_cost_per_mass.is_some(),
        unit_cost_per_mass,
        total_cost,
        warnings: Vec::new(),
    })
}
