//! `eos.pr_lee_kesler_phase` - `SystemPrLeeKeslerEos`'s phase state.
//!
//! Spec: `specs/models/eos/pr_lee_kesler_phase.toml`. Term 1 is plain
//! `AttractiveTermPr`: the class's own javadoc says the Lee-Kesler enthalpy override is
//! not implemented and the departures are Peng-Robinson's.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::PrLeeKeslerPhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemPrLeeKeslerEos` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn pr_lee_kesler_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<PrLeeKeslerPhaseResult> {
    let spec = &model_gen::PR_LEE_KESLER_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::LeeKesler,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(PrLeeKeslerPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
