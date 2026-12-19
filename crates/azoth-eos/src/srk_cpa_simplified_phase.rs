//! The simplified Soave-Redlich-Kwong CPA phase state.
//!
//! `SystemSrkCPAs`: the fitted SRK-CPA attraction and interaction column, with the
//! association's classical radial distribution `g = 1/(1 - 1.9 eta)`.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::model_gen;
use crate::results::SrkCpaSimplifiedPhaseResult;

/// One simplified SRK-CPA phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `z` is not a composition or a name is
///   not in the databank.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
pub fn srk_cpa_simplified_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<SrkCpaSimplifiedPhaseResult> {
    let state = crate::cpa_phase::cpa_phase(
        &model_gen::SRK_CPA_SIMPLIFIED_PHASE_SPEC,
        components,
        crate::cpa_phase::CpaPhaseFamily::simplified(),
        t,
        p,
        z,
        compressed_phase,
    )?;
    Ok(SrkCpaSimplifiedPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: azoth_core::units::joules_per_mole(state.h_res),
        s_res: azoth_core::units::joules_per_mole_kelvin(state.s_res),
        warnings: state.warnings,
    })
}
