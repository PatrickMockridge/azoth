//! `eos.won_wax_fugacity` - the Won wax solid-solution coefficients.
//!
//! Spec: `specs/models/eos/won_wax_fugacity.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! NeqSim's `ComponentWonWax.fugcoef2`: the shared solid coefficient
//! ([`crate::wax_model::solid_coefficient`]) with the Won solubility-parameter activity
//! coefficient in its logarithmic term. The activity coefficient is the whole of the
//! difference between this model's coefficient and Pedersen's, and it is a function of the
//! wax phase's own former composition - so the flash rebuilds it at every trial.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::WonWaxFugacityResult;
use crate::wax_model::{self, WaxModel};

/// The Won model's solid fugacity coefficients at a wax phase state.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not a former composition, a former
///   carries no molar mass or fusion data, a correlation is not finite, or the host's cubic
///   is not PR or SRK.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn won_wax_fugacity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    x: &[f64],
) -> Result<WonWaxFugacityResult> {
    let spec = &model_gen::WON_WAX_FUGACITY_SPEC;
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
        wax_model::model_coefficients(mixture, t.value, p.value, x, WaxModel::Won)?;
    Ok(WonWaxFugacityResult {
        fugacity_coefficient,
        activity_coefficient,
        warnings,
    })
}
