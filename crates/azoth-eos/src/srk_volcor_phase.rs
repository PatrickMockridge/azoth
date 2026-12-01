//! `eos.srk_volcor_phase` - `PhaseSrkEosvolcor`'s translated-volume phase state.
//!
//! Spec: `specs/models/eos/srk_volcor_phase.toml`. The base cubic is translated by
//! `c_mix = sum x_i c_i`, with `c_i` from `ComponentSrkvolcor.getVolumeCorrection`;
//! the identity and its limit are recorded in [`crate::volcor_phase`].

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::cubic::Cubic;
use crate::mixture::Component;
use crate::model_gen;
use crate::results::SrkVolcorPhaseResult;
use crate::volcor_phase::volcor_state;

/// One `SystemSrkEosvolcor` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, no volume
///   root exists on the chosen side, or the translated volume is not positive.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn srk_volcor_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<SrkVolcorPhaseResult> {
    let spec = &model_gen::SRK_VOLCOR_PHASE_SPEC;
    let state = volcor_state(
        spec,
        Cubic::Srk,
        |component: &Component| component.volume_shift_srk,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(SrkVolcorPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        translation: cubic_meters_per_mole(state.translation),
        warnings: state.warnings,
    })
}
