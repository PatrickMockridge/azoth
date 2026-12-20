//! The Statoil Soave-Redlich-Kwong CPA phase with the site-reduced Broyden solver.
//!
//! `SystemSrkCPAstatoilReduced`: the same equation of state as
//! `eos.srk_cpa_statoil_phase`, with `PhaseSrkCPAreduced`'s site-type coupled
//! Newton/Broyden solve.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::coupled_site_solver::CoupledVariant;
use crate::model_gen;
use crate::results::SrkCpaStatoilReducedPhaseResult;

/// One site-reduced Broyden Statoil SRK-CPA phase's state at a temperature, pressure and
/// composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `z` is not a composition or a name is
///   not in the databank.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
pub fn srk_cpa_statoil_reduced_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<SrkCpaStatoilReducedPhaseResult> {
    let state = crate::cpa_phase::cpa_phase_with_coupled_solver(
        &model_gen::SRK_CPA_STATOIL_REDUCED_PHASE_SPEC,
        components,
        crate::cpa_phase::CpaPhaseFamily::statoil(),
        t,
        p,
        z,
        compressed_phase,
        CoupledVariant::Reduced,
    )?;
    Ok(SrkCpaStatoilReducedPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: azoth_core::units::joules_per_mole(state.h_res),
        s_res: azoth_core::units::joules_per_mole_kelvin(state.s_res),
        warnings: state.warnings,
    })
}
