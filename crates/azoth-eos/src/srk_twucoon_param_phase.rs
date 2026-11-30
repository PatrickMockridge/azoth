//! `eos.srk_twucoon_param_phase` - the phase state of an SRK Twu-Coon parameter fluid.
//!
//! Spec: `specs/models/eos/srk_twucoon_param_phase.toml`. A *direct* model: the root is
//! the cubic's, chosen by ordering, so no iteration and no `algorithm` block.
//!
//! NeqSim's `SystemSrkTwuCoonParamEos`: SRK with the classic `KIJSRK` matrix and
//! `attractiveTermNumber = 12`, which installs `AttractiveTermTwuCoonParam` on every
//! component with its own `COMP.csv` `TwuCoon1..3`. The assembly is
//! [`crate::databank::srk_twucoon_param_mixture_of`]'s; this module is the model's
//! surface.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::model_gen;
use crate::results::SrkTwucoonParamPhaseResult;

/// One SRK Twu-Coon parameter phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not one entry per component or is
///   not a composition, a name is not in the databank, an ion is named, or
///   `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn srk_twucoon_param_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<SrkTwucoonParamPhaseResult> {
    let state = crate::cpa_phase::cpa_phase_with(
        &model_gen::SRK_TWUCOON_PARAM_PHASE_SPEC,
        components,
        T,
        P,
        x,
        compressed_phase,
        "x",
        |names| Ok(crate::databank::srk_twucoon_param_mixture_of(names, None)?.0),
    )?;

    Ok(SrkTwucoonParamPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        warnings: state.warnings,
    })
}
