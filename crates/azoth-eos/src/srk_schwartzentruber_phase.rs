//! `eos.srk_schwartzentruber_phase` - `SystemSrkSchwartzentruberEos`'s phase state.
//!
//! Spec: `specs/models/eos/srk_schwartzentruber_phase.toml`. Term 2 is
//! `AttractiveTermSchwartzentruber` over the databank's `schwartzentruber1..3`.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::SrkSchwartzentruberPhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemSrkSchwartzentruberEos` phase's state.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn srk_schwartzentruber_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<SrkSchwartzentruberPhaseResult> {
    let spec = &model_gen::SRK_SCHWARTZENTRUBER_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::Schwartzentruber,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(SrkSchwartzentruberPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
