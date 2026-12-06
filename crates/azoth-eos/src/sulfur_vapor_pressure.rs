//! `eos.sulfur_vapor_pressure` - the Meyer sulfur vapour-pressure table.
//!
//! Linear in `ln P` against `1/T` between seventeen anchors.
//! Spec: `specs/calcs/eos/sulfur_vapor_pressure.toml`.

use azoth_core::units::{ThermodynamicTemperature, pascals};
use azoth_core::{Result, apply_checks};

use crate::results::SulfurVaporPressureResult;
use crate::spec_gen;
use crate::sulfur_data::vapour_pressure_bar;

/// The equilibrium sulfur vapour pressure, Pa.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a temperature outside the table's 312.15-1308.15 K.
pub fn sulfur_vapor_pressure(t: ThermodynamicTemperature) -> Result<SulfurVaporPressureResult> {
    let spec = &spec_gen::SULFUR_VAPOR_PRESSURE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    Ok(SulfurVaporPressureResult {
        vapour_pressure: pascals(vapour_pressure_bar(t.value) * 1.0e5),
        warnings,
    })
}
