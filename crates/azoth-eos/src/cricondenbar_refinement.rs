//! `eos.cricondenbar_refinement` - refine a traced pressure maximum.
//!
//! Spec: `specs/models/eos/cricondenbar_refinement.toml`
//!
//! `CricondenBarFlash.run` calls `EnvelopeExtremum.refine(..., true)`; the arithmetic
//! is the shared corrector in [`crate::envelope_extremum`].

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{Result, apply_checks};

use crate::envelope_extremum::refine;
use crate::mixture::Mixture;
use crate::model_gen;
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
    // The spec's own input checks, in the class's order: an unusable seed is an
    // out-of-range input here, as it is in the Python mirror, rather than the
    // invalid-input refusal the corrector's internal guard reports.
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::CRICONDENBAR_REFINEMENT_SPEC.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "beta" => Some(beta),
            _ => None,
        },
        &mut warnings,
    )?;
    let refined = refine(mixture, t, p, z, x, y, beta, true)?;
    Ok(CricondenbarRefinementResult {
        temperature: kelvins(refined.temperature),
        pressure: pascals(refined.pressure),
        liquid_composition: refined.liquid,
        vapour_composition: refined.vapour,
        k: refined.k,
        vapour_fraction: refined.beta,
        warnings,
    })
}
