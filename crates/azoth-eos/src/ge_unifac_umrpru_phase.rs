//! `eos.ge_unifac_umrpru_phase` - a UNIFAC-UMR-PRU liquid's fugacity coefficients.
//!
//! Spec: `specs/models/eos/ge_unifac_umrpru_phase.toml`.
//!
//! NeqSim's `PhaseGEUnifacUMRPRU` inherits `ComponentGE.fugcoef`; the gamma is the same
//! UMR-PRU model `eos.unifac_umrpru_activity_coefficients` ports, and the reference
//! states are the shared GE phase's.

use azoth_core::Result;
use azoth_core::units::{kelvins, pascals};

use crate::cpa_phase::check_phase_inputs;
use crate::databank::{self, UmrpruSet};
use crate::ge_phase::ge_fugacities_with_references;
use crate::model_gen;
use crate::results::GeUnifacUmrpruPhaseResult;
use crate::unifac_umrpru_activity_coefficients::unifac_umrpru_activity_coefficients;

/// The fugacity coefficients of a liquid whose non-ideality is UNIFAC-UMR-PRU's.
///
/// # Errors
/// Propagates the activity model's composition and temperature checks, the databank's
/// name resolution, and the shared GE phase's reference-state refusals.
#[allow(non_snake_case)] // `T`, `P` and `x` are the symbols in the chemistry
pub fn ge_unifac_umrpru_phase(
    components: &[String],
    parameters: &str,
    T: f64,
    P: f64,
    x: &[f64],
) -> Result<GeUnifacUmrpruPhaseResult> {
    check_phase_inputs(
        &model_gen::GE_UNIFAC_UMRPRU_PHASE_SPEC,
        kelvins(T),
        pascals(P),
        x,
        x.len(),
        "x",
    )?;
    let set = match parameters.trim() {
        "umrmc" => UmrpruSet::Umrmc,
        "umrcpa" => UmrpruSet::Umrcpa,
        _ => UmrpruSet::Umr,
    };
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let params = databank::unifac_umrpru_parameters(&names, set)?;
    let activity = unifac_umrpru_activity_coefficients(&params, T, x)?;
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
            let subset_params = databank::unifac_umrpru_parameters(&subset, set)?;
            Ok(unifac_umrpru_activity_coefficients(&subset_params, T, &reference.x)?.gamma[0])
        },
    )?;

    let ln_gamma: Vec<f64> = activity.gamma.iter().map(|gamma| gamma.ln()).collect();
    Ok(GeUnifacUmrpruPhaseResult {
        gamma: activity.gamma,
        ln_gamma,
        ln_phi: fugacities.ln_phi,
        p_sat: fugacities.p_sat.into_iter().map(pascals).collect(),
        henry: fugacities.henry.into_iter().map(pascals).collect(),
        gamma_inf: fugacities.gamma_inf,
        warnings: fugacities.warnings,
    })
}
