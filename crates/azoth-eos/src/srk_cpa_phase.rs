//! The Soave-Redlich-Kwong CPA phase state.
//!
//! `PhaseSrkCPA` as a *model*: the cubic's attraction and covolume replaced by each
//! component's fitted `aCPA_SRK`/`bCPA_SRK`, mixed with the `cpakij_SRK` column, and the
//! Wertheim association contribution added to the residual Helmholtz energy.
//!
//! The arithmetic is the family's alone in one place - see [`crate::cpa_phase`] - and what
//! is here is the family: `Cubic::Srk`, which `AssociationCubic::of` turns into the fitted
//! set and the interaction column this model reads.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::mixture::{Mixture, RootSide};
use crate::model_gen;
use crate::results::SrkCpaPhaseResult;

/// One CPA phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `z` is not one entry per component, is not
///   a composition, or a name is not in the databank.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume root
///   exists above the mixture's covolume.
pub fn srk_cpa_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<SrkCpaPhaseResult> {
    let state = crate::cpa_phase::cpa_phase(
        &model_gen::SRK_CPA_PHASE_SPEC,
        components,
        crate::cpa_phase::CpaPhaseFamily::new(crate::Cubic::Srk),
        t,
        p,
        z,
        compressed_phase,
    )?;
    Ok(SrkCpaPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: azoth_core::units::joules_per_mole(state.h_res),
        s_res: azoth_core::units::joules_per_mole_kelvin(state.s_res),
        warnings: state.warnings,
    })
}

/// A mixture's phase state without the databank, for a caller that has one already.
///
/// # Errors
/// As [`srk_cpa_phase`], without the names.
pub fn srk_cpa_phase_of(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    side: RootSide,
) -> Result<SrkCpaPhaseResult> {
    let state = crate::cpa_phase::phase_state_of(mixture, t, p, z, side)?;
    Ok(SrkCpaPhaseResult {
        z_factor: state.z_factor,
        ln_phi: state.ln_phi,
        h_res: azoth_core::units::joules_per_mole(state.h_res),
        s_res: azoth_core::units::joules_per_mole_kelvin(state.s_res),
        warnings: state.warnings,
    })
}
