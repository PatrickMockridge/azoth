//! `eos.cricondenbar_refinement` - refine a traced pressure maximum.
//!
//! Spec: `specs/models/eos/cricondenbar_refinement.toml`
//!
//! `CricondenBarFlash.run` calls `EnvelopeExtremum.refine(..., true)`; the arithmetic
//! is the shared corrector in [`crate::envelope_extremum`].

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};

use crate::envelope_extremum::refine;
use crate::mixture::Mixture;
use crate::results::CricondenbarRefinementResult;

/// Refine a traced cricondenbar.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if the seed has a non-positive or
///   non-finite `T`/`P`, a `beta` outside `[0, 1]`, a composition of the wrong length
///   or sum, a non-positive or non-distinct phase composition, or fewer than two seed
///   components.
/// * [`azoth_core::AzothError::SolverNotConverged`] if the corrector, the tangent solve
///   or the extremum search fails.
pub fn cricondenbar_refinement(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    x: &[f64],
    y: &[f64],
    beta: f64,
) -> Result<CricondenbarRefinementResult> {
    let refined = refine(mixture, t, p, z, x, y, beta, true)?;
    Ok(CricondenbarRefinementResult {
        temperature: kelvins(refined.temperature),
        pressure: pascals(refined.pressure),
        liquid_composition: refined.liquid,
        vapour_composition: refined.vapour,
        k: refined.k,
        vapour_fraction: refined.beta,
        warnings: Vec::new(),
    })
}
