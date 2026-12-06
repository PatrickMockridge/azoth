//! `eos.humid_air_enthalpy` - humid-air specific enthalpy on a dry-air basis.
//!
//! Spec: `specs/calcs/eos/humid_air_enthalpy.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::HumidAirEnthalpyResult;
use crate::spec_gen;

/// The specific enthalpy, J/kg of dry air.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-finite temperature or a negative humidity
///   ratio.
pub fn humid_air_enthalpy(
    t: ThermodynamicTemperature,
    humidity_ratio: f64,
) -> Result<HumidAirEnthalpyResult> {
    let spec = &spec_gen::HUMID_AIR_ENTHALPY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "humidity_ratio" => Some(humidity_ratio),
            _ => None,
        },
        &mut warnings,
    )?;
    if !t.value.is_finite() {
        return Err(AzothError::out_of_range(
            "T",
            t.value,
            "a non-finite temperature is not a state",
        ));
    }

    let t_celsius = t.value - 273.15;
    let kilojoules = 1.006 * t_celsius + humidity_ratio * (2501.0 + 1.86 * t_celsius);

    Ok(HumidAirEnthalpyResult {
        enthalpy: joules_per_kilogram(1000.0 * kilojoules),
        warnings,
    })
}
