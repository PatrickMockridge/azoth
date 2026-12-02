//! `eos.ionic_aqueous_phase_equilibrium` - the general water-rich ionic scope of
//! NeqSim's `IonicAqueousPhaseEquilibrium`.
//!
//! Spec: `specs/models/eos/ionic_aqueous_phase_equilibrium.toml`. The class is a
//! package-private facade: it constructs `CO2BrinePhaseEquilibrium` and calls
//! `runIonicAqueousRootSearch()`, which is the shared `run(true)`. The differences from
//! the CO2/brine model are the applicability predicate, the seed loop over every positive
//! molecular solute, and the absence of the CO2-rich-phase acceptance check; the solve
//! itself is [`crate::co2_brine_phase_equilibrium::solve`] with the flag set.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::co2_brine_phase_equilibrium::solve;
use crate::model_gen;
use crate::results::IonicAqueousPhaseEquilibriumResult;

/// The dual-cubic-root phase selection for a non-reactive water-rich ionic feed.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `moles` is not one entry per component or
///   is not a feed, a name is not in the databank, or the feed is outside the general
///   water-rich ionic scope.
/// * [`azoth_core::AzothError::PropertyUnavailable`] if a component carries no heat-capacity
///   coefficients.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, an unstable feed's
///   split does not converge, or the answer fails its acceptance checks.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn ionic_aqueous_phase_equilibrium(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    moles: &[f64],
) -> Result<IonicAqueousPhaseEquilibriumResult> {
    let spec = &model_gen::IONIC_AQUEOUS_PHASE_EQUILIBRIUM_SPEC;
    let solved = solve(spec, components, T, P, moles, true)?;
    Ok(IonicAqueousPhaseEquilibriumResult {
        phase_count: solved.phase_count,
        accepted_root: solved.accepted_root,
        phase_fractions: solved.phase_fractions,
        x: solved.x,
        ln_phi: solved.ln_phi,
        minimum_trial_distance: solved.minimum_trial_distance,
        iterations: solved.iterations,
        max_material_balance_residual: solved.max_material_balance_residual,
        max_log_fugacity_residual: solved.max_log_fugacity_residual,
        warnings: solved.warnings,
    })
}
