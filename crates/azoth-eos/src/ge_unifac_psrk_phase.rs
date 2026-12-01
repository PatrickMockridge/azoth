//! `eos.ge_unifac_psrk_phase` - a UNIFAC-PSRK activity-coefficient liquid's fugacities.
//!
//! Spec: `specs/models/eos/ge_unifac_psrk_phase.toml`.
//!
//! NeqSim's `PhaseGEUnifacPSRK` inherits `ComponentGE.fugcoef`; the gamma is the same
//! UNIFAC-PSRK model `eos.unifac_psrk_activity_coefficients` ports, and the reference
//! states are the shared GE phase's.

use azoth_core::units::pascals;
use azoth_core::{Result, apply_checks};

use crate::databank;
use crate::ge_phase::ge_fugacities_with_references;
use crate::model_gen;
use crate::results::GeUnifacPsrkPhaseResult;
use crate::unifac_psrk_activity_coefficients::unifac_psrk_activity_coefficients;

/// The fugacity coefficients of a liquid whose non-ideality is UNIFAC-PSRK's.
///
/// # Errors
/// Propagates the activity model's composition and temperature checks, the databank's
/// name resolution, and the shared GE phase's reference-state refusals.
#[allow(non_snake_case)] // `T`, `P` and `x` are the symbols in the chemistry
pub fn ge_unifac_psrk_phase(
    components: &[String],
    T: f64,
    P: f64,
    x: &[f64],
) -> Result<GeUnifacPsrkPhaseResult> {
    let spec = &model_gen::GE_UNIFAC_PSRK_PHASE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T),
            "P" => Some(P),
            _ => None,
        },
        &mut warnings,
    )?;

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let params = databank::unifac_psrk_parameters(&names)?;
    let activity = unifac_psrk_activity_coefficients(&params, T, x)?;
    let references = databank::ge_nrtl_phase_parameters(&names, None)?.references;
    let water = names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("water"));

    let fugacities = ge_fugacities_with_references(
        &activity.gamma,
        &references,
        x,
        water,
        T,
        P,
        |_, reference| {
            let subset: Vec<&str> = reference
                .indices
                .iter()
                .map(|&index| names[index])
                .collect();
            let subset_params = databank::unifac_psrk_parameters(&subset)?;
            Ok(unifac_psrk_activity_coefficients(&subset_params, T, &reference.x)?.gamma[0])
        },
    )?;
    warnings.extend(fugacities.warnings);

    let ln_gamma: Vec<f64> = activity.gamma.iter().map(|gamma| gamma.ln()).collect();
    Ok(GeUnifacPsrkPhaseResult {
        gamma: activity.gamma,
        ln_gamma,
        ln_phi: fugacities.ln_phi,
        p_sat: fugacities.p_sat.into_iter().map(pascals).collect(),
        henry: fugacities.henry.into_iter().map(pascals).collect(),
        gamma_inf: fugacities.gamma_inf,
        warnings,
    })
}
