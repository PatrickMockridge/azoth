//! `eos.humid_air_humidity_ratio` - humidity ratio from relative humidity.
//!
//! Spec: `specs/calcs/eos/humid_air_humidity_ratio.toml`.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::humid_air_saturation::{EPSILON, saturation_pressure_water};
use crate::results::HumidAirHumidityRatioResult;
use crate::spec_gen;

/// The humidity ratio, kg of water per kg of dry air.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on `T` outside `(0, 647.096]` K or where the
///   saturation curve is not finite, on a non-positive `P`, or on `P` at or below
///   the water partial pressure.
pub fn humid_air_humidity_ratio(
    t: ThermodynamicTemperature,
    p: Pressure,
    relative_humidity: f64,
) -> Result<HumidAirHumidityRatioResult> {
    let spec = &spec_gen::HUMID_AIR_HUMIDITY_RATIO_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "relative_humidity" => Some(relative_humidity),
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
    let p_w = relative_humidity * p_sat;
    if p.value <= p_w {
        return Err(AzothError::out_of_range(
            "P",
            p.value,
            "the total pressure is at or below the water partial pressure, which is not a moist-air state",
        ));
    }

    Ok(HumidAirHumidityRatioResult {
        humidity_ratio: EPSILON * p_w / (p.value - p_w),
        warnings,
    })
}
