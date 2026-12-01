//! `eos.pr_delft1998_phase` - `SystemPrEosDelft1998`'s phase state.
//!
//! Spec: `specs/models/eos/pr_delft1998_phase.toml`. Term 7 is
//! `AttractiveTermPrDelft1998`, whose methane branch is a fitted cubic and whose other
//! components take the PR78 Soave form; the state is one root, no flash.
//!
//! **The class's two-argument constructor never sets term 7** - it calls
//! `super(T, P, false)` - so this is the three-argument constructor's equation.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::PrDelft1998PhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemPrEosDelft1998` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn pr_delft1998_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<PrDelft1998PhaseResult> {
    let spec = &model_gen::PR_DELFT1998_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::Delft1998,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(PrDelft1998PhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
