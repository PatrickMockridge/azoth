//! `eos.genrtl_modified_phase` - the fugacity coefficients of a modified-NRTL liquid.
//!
//! Spec: `specs/models/eos/genrtl_modified_phase.toml`. Oracle:
//! `validation/neqsim/captures/ge_gamma_probe.tsv`.
//!
//! NeqSim's `PhaseGENRTLmodifiedHV` and `PhaseGENRTLmodifiedWS` inherit
//! `ComponentGE.fugcoef`: `gamma_i P0_i / P` on the solvent arm and
//! `(gamma_i / gamma_i^inf) H_i / P` on the Henry arm. The gamma is the modified-NRTL
//! model; the reference states and the composition are the shared GE phase's.

use azoth_core::units::pascals;
use azoth_core::{AzothError, Result, apply_checks};

use crate::databank;
use crate::ge_phase::ge_fugacities_with_references;
use crate::genrtl_modified_activity_coefficients::{
    GenrtlRule, genrtl_modified_activity_coefficients, modified_ln_gamma,
};
use crate::model_gen;
use crate::results::GenrtlModifiedPhaseResult;

/// The fugacity coefficients of a liquid whose non-ideality is the modified NRTL.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `x` is not a composition, `T` or `P` is not positive,
///   or the names do not resolve.
/// * [`AzothError::PropertyUnavailable`] for the reference-state refusals the generic GE
///   phase makes.
#[allow(non_snake_case)] // `T`, `P` and `x` are the symbols in the chemistry
pub fn genrtl_modified_phase(
    components: &[String],
    rule: GenrtlRule,
    T: f64,
    P: f64,
    x: &[f64],
) -> Result<GenrtlModifiedPhaseResult> {
    let spec = &model_gen::GENRTL_MODIFIED_PHASE_SPEC;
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

    // The activity model makes the component, composition and T checks, so the phase does
    // not restate them.
    let activity = genrtl_modified_activity_coefficients(components, rule, T, x)?;
    warnings.extend(activity.warnings);

    if components.len() != x.len() {
        return Err(AzothError::invalid_input(
            "x",
            "the composition and the component list differ in length",
        ));
    }
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let params = databank::ge_nrtl_phase_parameters(&names, None)?;
    let water = params
        .names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("water"));

    let fugacities = ge_fugacities_with_references(
        &activity.gamma,
        &params.references,
        x,
        water,
        T,
        P,
        |_, reference| {
            let subset: Vec<String> = reference
                .indices
                .iter()
                .map(|&index| components[index].clone())
                .collect();
            let ln_gamma = modified_ln_gamma(&subset, rule, T, &reference.x)?;
            Ok(ln_gamma[0].exp())
        },
    )?;
    warnings.extend(fugacities.warnings);

    let ln_gamma: Vec<f64> = activity.gamma.iter().map(|gamma| gamma.ln()).collect();
    Ok(GenrtlModifiedPhaseResult {
        gamma: activity.gamma,
        ln_gamma,
        ln_phi: fugacities.ln_phi,
        p_sat: fugacities.p_sat.into_iter().map(pascals).collect(),
        henry: fugacities.henry.into_iter().map(pascals).collect(),
        gamma_inf: fugacities.gamma_inf,
        warnings,
    })
}
