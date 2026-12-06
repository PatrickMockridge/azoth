//! `eos.humid_air_relative_humidity` - relative humidity from humidity ratio.
//!
//! Spec: `specs/calcs/eos/humid_air_relative_humidity.toml`.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::humid_air_saturation::{EPSILON, saturation_pressure_water};
use crate::results::HumidAirRelativeHumidityResult;
use crate::spec_gen;

/// The relative humidity as a fraction.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on `T` outside `(0, 647.096]` K or where the
///   saturation curve is not finite, on a non-positive `P`, or on a negative
///   humidity ratio.
pub fn humid_air_relative_humidity(
    t: ThermodynamicTemperature,
    p: Pressure,
    humidity_ratio: f64,
) -> Result<HumidAirRelativeHumidityResult> {
    let spec = &spec_gen::HUMID_AIR_RELATIVE_HUMIDITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "humidity_ratio" => Some(humidity_ratio),
            _ => None,
        },
        &mut warnings,
    )?;

    let p_sat = saturation_pressure_water(t.value);
    if !p_sat.is_finite() || p_sat <= 0.0 {
        return Err(AzothError::out_of_range(
            "T",
            t.value,
            "the saturation curve is not a finite positive pressure at this temperature",
        ));
    }

    Ok(HumidAirRelativeHumidityResult {
        relative_humidity: humidity_ratio * p.value / (EPSILON + humidity_ratio) / p_sat,
        warnings,
    })
}
