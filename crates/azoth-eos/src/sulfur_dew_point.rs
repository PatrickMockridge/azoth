//! `eos.sulfur_dew_point` - the bisection inversion of the sulfur vapour-pressure table.
//!
//! Spec: `specs/calcs/eos/sulfur_dew_point.toml`.

use azoth_core::units::{Pressure, kelvins};
use azoth_core::{Result, apply_checks};

use crate::results::SulfurDewPointResult;
use crate::spec_gen;
use crate::sulfur_data::dew_point_temperature_k;

/// The sulfur dew-point temperature, K.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a partial pressure outside the table's ends.
pub fn sulfur_dew_point(sulfur_partial_pressure: Pressure) -> Result<SulfurDewPointResult> {
    let spec = &spec_gen::SULFUR_DEW_POINT_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "sulfur_partial_pressure" => Some(sulfur_partial_pressure.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_bar = sulfur_partial_pressure.value / 1.0e5;
    Ok(SulfurDewPointResult {
        dew_point: kelvins(dew_point_temperature_k(pressure_bar)),
        warnings,
    })
}
