//! `eos.tst_phase` - the Twu-Sim-Tassone phase state.
//!
//! Spec: `specs/models/eos/tst_phase.toml`. NeqSim's `PhaseTSTEos` is Peng-Robinson's
//! geometry with Soave's rounded Omega pair and Twu's alpha. Its `uEOS`/`wEOS` fields
//! are assigned but never read in arithmetic; the Rackett volume correction on
//! `ComponentTST` is not read by the phase volume either.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::cpa_phase::{check_phase_inputs, phase_state_of, side_of};
use crate::model_gen;
use crate::results::TstPhaseResult;

/// One TST phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not one entry per component or is
///   not a composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn tst_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<TstPhaseResult> {
    let spec = &model_gen::TST_PHASE_SPEC;
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;

    let side = side_of(compressed_phase)?;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = crate::databank::mixture_of(&names, crate::Cubic::Tst, None)?;
    let state = phase_state_of(&mixture, T, P, x, side)?;

    Ok(TstPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
