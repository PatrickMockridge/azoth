//! `eos.coutinho_wax_fugacity` - the Coutinho predictive-UNIQUAC coefficients.
//!
//! Spec: `specs/models/eos/coutinho_wax_fugacity.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! NeqSim's `ComponentCoutinhoWax.fugcoef2`: the shared solid coefficient
//! ([`crate::wax_model::solid_coefficient`]) with the predictive-UNIQUAC activity coefficient
//! in its logarithmic term. The residual term's interaction energy is the shorter chain's
//! sublimation enthalpy, and the component's own fusion data are read where the table states
//! them.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::CoutinhoWaxFugacityResult;
use crate::wax_model::{self, WaxModel};

/// The Coutinho model's solid fugacity coefficients at a wax phase state.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not a former composition, a former
///   carries no molar mass, a correlation is not finite or positive, or the host's cubic is
///   not PR or SRK.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn coutinho_wax_fugacity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    x: &[f64],
) -> Result<CoutinhoWaxFugacityResult> {
    let spec = &model_gen::COUTINHO_WAX_FUGACITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;
    let (fugacity_coefficient, activity_coefficient) =
        wax_model::model_coefficients(mixture, t.value, p.value, x, WaxModel::Coutinho)?;
    Ok(CoutinhoWaxFugacityResult {
        fugacity_coefficient,
        activity_coefficient,
        warnings,
    })
}
