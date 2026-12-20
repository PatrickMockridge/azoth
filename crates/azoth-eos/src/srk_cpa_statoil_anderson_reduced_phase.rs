//! The Statoil Soave-Redlich-Kwong CPA phase with site-reduced Anderson site fractions.
//!
//! `SystemSrkCPAstatoilAndersonReduced`: the same equation of state as
//! `eos.srk_cpa_statoil_phase`, with `PhaseSrkCPAandersonReduced`'s equivalent
//! site types and reduced Anderson iteration in place of the nested solve.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::association::SiteSolver;
use crate::model_gen;
use crate::results::SrkCpaStatoilAndersonReducedPhaseResult;

/// One site-reduced Anderson-accelerated Statoil SRK-CPA phase's state at a temperature,
/// pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `z` is not a composition or a name is
///   not in the databank.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
pub fn srk_cpa_statoil_anderson_reduced_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<SrkCpaStatoilAndersonReducedPhaseResult> {
    let state = crate::cpa_phase::cpa_phase_with_site_solver(
        &model_gen::SRK_CPA_STATOIL_ANDERSON_REDUCED_PHASE_SPEC,
        components,
        crate::cpa_phase::CpaPhaseFamily::statoil(),
        t,
        p,
        z,
        compressed_phase,
        SiteSolver::AndersonReduced,
    )?;
    Ok(SrkCpaStatoilAndersonReducedPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: azoth_core::units::joules_per_mole(state.h_res),
        s_res: azoth_core::units::joules_per_mole_kelvin(state.s_res),
        warnings: state.warnings,
    })
}
