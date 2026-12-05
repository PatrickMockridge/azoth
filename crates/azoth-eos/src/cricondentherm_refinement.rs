//! `eos.cricondentherm_refinement` - refine a traced temperature maximum.
//!
//! Spec: `specs/models/eos/cricondentherm_refinement.toml`
//!
//! `CricondenThermFlash.run` calls `EnvelopeExtremum.refine(..., false)`; the arithmetic
//! is the shared corrector in [`crate::envelope_extremum`].

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{Result, apply_checks};

use crate::envelope_extremum::refine;
use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::CricondenthermRefinementResult;

/// Refine a traced cricondentherm.
///
/// The errors are those of [`crate::cricondenbar_refinement::cricondenbar_refinement`].
pub fn cricondentherm_refinement(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    x: &[f64],
    y: &[f64],
    beta: f64,
) -> Result<CricondenthermRefinementResult> {
    // The same spec input checks the cricondenbar wrapper applies, so a non-positive seed
    // is the out-of-range refusal the Python mirror reports.
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::CRICONDENTHERM_REFINEMENT_SPEC.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "beta" => Some(beta),
            _ => None,
        },
        &mut warnings,
    )?;
    let refined = refine(mixture, t, p, z, x, y, beta, false)?;
    Ok(CricondenthermRefinementResult {
        temperature: kelvins(refined.temperature),
        pressure: pascals(refined.pressure),
        liquid_composition: refined.liquid,
        vapour_composition: refined.vapour,
        k: refined.k,
        vapour_fraction: refined.beta,
        warnings,
    })
}
