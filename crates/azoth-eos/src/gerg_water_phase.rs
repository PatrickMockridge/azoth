//! `eos.gerg_water_phase` - `SystemGERGwaterEos`'s phase state.
//!
//! Spec: `specs/models/eos/gerg_water_phase.toml`. Term 10 is `AttractiveTermGERG` on
//! every component and `PhasePrEos`; water takes the ISO 18453 coefficients and every
//! other component delegates to `AttractiveTermPr`. The state is one root of the cubic,
//! no flash.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin,
};

use crate::model_gen;
use crate::results::GergWaterPhaseResult;
use crate::selector_phase::{Selector, selector_state};

/// One `SystemGERGwaterEos` phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is the wrong length or not a
///   composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists on the chosen side.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn gerg_water_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<GergWaterPhaseResult> {
    let spec = &model_gen::GERG_WATER_PHASE_SPEC;
    let state = selector_state(
        spec,
        Selector::GergWater,
        components,
        T,
        P,
        x,
        compressed_phase,
    )?;
    Ok(GergWaterPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: joules_per_mole(state.h_res),
        s_res: joules_per_mole_kelvin(state.s_res),
        cp_res: joules_per_mole_kelvin(state.cp_res),
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        warnings: state.warnings,
    })
}
