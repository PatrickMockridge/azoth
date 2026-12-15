//! Reference fugacities for the electrolyte-CPA phase activity coefficients.
//!
//! `Phase.getLogActivityCoefficient(k, p)` is `ln phi_k - ln phi_k^reference`, with the
//! reference chosen per component by its `REFERENCESTATETYPE`: a `solvent` takes a pure
//! phase of itself, anything else a binary of `1e-10` mol of the component beside `10` mol
//! of water, both at the same `T` and `P` on the liquid root. `eos.calc_ionic_composition`
//! reads these; the reactive amine models use the same functions so the two cannot part.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::mixture::RootSide;

/// The solute's amount in the infinite-dilution binary, the class's own.
pub const DILUTE_MOLES: f64 = 1.0e-10;

/// The solvent's amount beside it, the class's own.
pub const SOLVENT_MOLES: f64 = 10.0;

/// `ln phi` of one component in a phase of itself, at the same `T` and `P`.
///
/// # Errors
/// As [`crate::furst_electrolyte::electrolyte_cpa_statoil_mixture_of`] and its root solve.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn pure_log_fugacity(name: &str, T: ThermodynamicTemperature, P: Pressure) -> Result<f64> {
    let (mixture, _) = crate::furst_electrolyte::electrolyte_cpa_statoil_mixture_of(&[name], None)?;
    let reduced = mixture.reduced_parameters(T, P)?;
    let state = mixture.phase_state(&reduced, &[1.0], RootSide::Liquid)?;
    Ok(state.ln_phi[0])
}

/// `ln phi` of one component at infinite dilution in `solvent`, at the same `T` and `P`.
///
/// # Errors
/// As [`crate::furst_electrolyte::electrolyte_cpa_statoil_mixture_of`] and its root solve.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn infinite_dilute_log_fugacity(
    name: &str,
    solvent: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<f64> {
    let total = DILUTE_MOLES + SOLVENT_MOLES;
    let x = [DILUTE_MOLES / total, SOLVENT_MOLES / total];
    let (mixture, _) =
        crate::furst_electrolyte::electrolyte_cpa_statoil_mixture_of(&[name, solvent], None)?;
    let reduced = mixture.reduced_parameters(T, P)?;
    let state = mixture.phase_state(&reduced, &x, RootSide::Liquid)?;
    Ok(state.ln_phi[0])
}
