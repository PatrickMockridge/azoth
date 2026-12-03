//! `eos.wilson_wax_fugacity` - the Wilson wax solid-solution coefficients.
//!
//! Spec: `specs/models/eos/wilson_wax_fugacity.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! NeqSim's `ComponentWaxWilson.fugcoef2`: the shared solid coefficient
//! ([`crate::wax_model::solid_coefficient`]) with Wilson's local-composition activity
//! coefficient in its logarithmic term. The cross interaction energy is the shorter chain's
//! own, so the coefficient is a function of the phase's former composition.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::WilsonWaxFugacityResult;
use crate::wax_model::{self, WaxModel};

/// The Wilson model's solid fugacity coefficients at a wax phase state.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if `x` is not a former composition, a former
///   carries no molar mass or fusion data, a correlation is not finite, or the host's cubic
///   is not PR or SRK.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn wilson_wax_fugacity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    x: &[f64],
) -> Result<WilsonWaxFugacityResult> {
    let spec = &model_gen::WILSON_WAX_FUGACITY_SPEC;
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
        wax_model::model_coefficients(mixture, t.value, p.value, x, WaxModel::Wilson)?;
    Ok(WilsonWaxFugacityResult {
        fugacity_coefficient,
        activity_coefficient,
        warnings,
    })
}
