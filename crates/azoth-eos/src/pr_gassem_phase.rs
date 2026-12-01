//! `eos.pr_gassem_phase` - `SystemPrGassemEos`'s phase state.
//!
//! Spec: `specs/models/eos/pr_gassem_phase.toml`. Term 8 is
//! `AttractiveTermPrGassem2001`; the state is one root of the cubic, no flash. The
//! class's `diffdiffalphaT` is a documented stub and the residual heat capacity reads it.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::PrGassemPhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemPrGassemEos` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn pr_gassem_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<PrGassemPhaseResult> {
    let spec = &model_gen::PR_GASSEM_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::Gassem2001,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(PrGassemPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
