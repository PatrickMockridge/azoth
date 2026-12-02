//! `eos.srk_matcop_phase` - `SystemSrkMathiasCopeman`'s phase state.
//!
//! Spec: `specs/models/eos/srk_matcop_phase.toml`. Term 4 is `AttractiveTermMatCop`
//! over the `MC1..3` set - the same term `eos.psrk_phase` carries.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::SrkMatcopPhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemSrkMathiasCopeman` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn srk_matcop_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<SrkMatcopPhaseResult> {
    let spec = &model_gen::SRK_MATCOP_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::MatCop,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(SrkMatcopPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
