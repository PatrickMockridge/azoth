//! `characterization.refinery_blend_source_ledger` - a batch's receipts under caller labels.
//!
//! Spec: `specs/models/characterization/refinery_blend_source_ledger.toml`. Oracle:
//! `validation/neqsim/captures/refinery_blend_probe.tsv`.
//!
//! The ledger pairs caller identifiers with an already-qualified batch receipt. It computes no
//! blend and infers no identity; it checks the identifiers and that the copied receipts close
//! to the batch totals.

use azoth_core::units::{Mass, Volume};
use azoth_core::{AzothError, Result};

use crate::refinery::FRACTION_CLOSURE_TOLERANCE;
use crate::results::{RefineryBlendSourceLedgerResult, RefineryLedgerReceipt};

/// One source row presented to the ledger.
#[derive(Debug, Clone, PartialEq)]
pub struct RefineryLedgerSource {
    /// The caller's label: non-empty, with no surrounding whitespace, unique.
    pub identifier: String,
    /// The batch's normalized mass fraction for this source.
    pub mass_fraction: f64,
    /// The source's mass in the batch.
    pub mass: Mass,
    /// The source's specific gravity on the batch basis.
    pub specific_gravity: f64,
    /// The source's ideal additive volume at 60 degF.
    pub additive_volume: Volume,
}

/// A batch's source receipts under caller labels.
///
/// # Errors
/// `InvalidInput` if there are no sources, an identifier is empty or has surrounding
/// whitespace, an identifier repeats, or the receipts' masses or volumes do not close to the
/// batch totals within `1e-12 * max(1, |expected|)`.
pub fn refinery_blend_source_ledger(
    batch_total_mass: Mass,
    batch_total_additive_volume: Volume,
    sources: &[RefineryLedgerSource],
) -> Result<RefineryBlendSourceLedgerResult> {
    if sources.is_empty() {
        return Err(AzothError::invalid_input(
            "sources",
            "a ledger of no sources has no receipts",
        ));
    }

    let mut receipts = Vec::with_capacity(sources.len());
    let mut resolved_mass = 0.0;
    let mut resolved_volume = 0.0;
    let mut identifiers: Vec<&str> = Vec::with_capacity(sources.len());
    for (index, source) in sources.iter().enumerate() {
        let identifier = source.identifier.as_str();
        if identifier.is_empty() || identifier.trim() != identifier {
            return Err(AzothError::invalid_input(
                format!("sources[{index}].identifier"),
                "source identifiers must be nonblank and have no surrounding whitespace",
            ));
        }
        if identifiers.contains(&identifier) {
            return Err(AzothError::invalid_input(
                format!("sources[{index}].identifier"),
                "source identifiers must be unique",
            ));
        }
        identifiers.push(identifier);
        resolved_mass += source.mass.value;
        resolved_volume += source.additive_volume.value;
        receipts.push(RefineryLedgerReceipt {
            source_index: index as f64,
            identifier: source.identifier.clone(),
            mass_fraction: source.mass_fraction,
            mass: source.mass,
            specific_gravity: source.specific_gravity,
            additive_volume: source.additive_volume,
            contributing: source.mass_fraction > 0.0,
        });
    }

    let mass_tolerance = FRACTION_CLOSURE_TOLERANCE * batch_total_mass.value.abs().max(1.0);
    if !resolved_mass.is_finite() || (resolved_mass - batch_total_mass.value).abs() > mass_tolerance
    {
        return Err(AzothError::invalid_input(
            "batch_total_mass",
            "the source-ledger mass does not close to the batch",
        ));
    }
    let volume_tolerance =
        FRACTION_CLOSURE_TOLERANCE * batch_total_additive_volume.value.abs().max(1.0);
    if !resolved_volume.is_finite()
        || (resolved_volume - batch_total_additive_volume.value).abs() > volume_tolerance
    {
        return Err(AzothError::invalid_input(
            "batch_total_additive_volume",
            "the source-ledger additive volume does not close to the batch",
        ));
    }

    Ok(RefineryBlendSourceLedgerResult {
        receipts,
        warnings: Vec::new(),
    })
}
