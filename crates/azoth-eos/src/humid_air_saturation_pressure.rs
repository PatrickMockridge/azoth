//! `eos.humid_air_saturation_pressure` - the water saturation pressure on the
//! humid-air path.
//!
//! The Wagner-Pruss liquid series above the triple point and the ice-sublimation fit
//! below it. Spec: `specs/calcs/eos/humid_air_saturation_pressure.toml`.

use azoth_core::units::{ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::humid_air_saturation::saturation_pressure_water;
use crate::results::HumidAirSaturationPressureResult;
use crate::spec_gen;

/// The saturation pressure of water, Pa.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on `T` outside `(0, 647.096]` K, or where the
///   branch is not a finite positive pressure.
pub fn humid_air_saturation_pressure(
    t: ThermodynamicTemperature,
) -> Result<HumidAirSaturationPressureResult> {
    let spec = &spec_gen::HUMID_AIR_SATURATION_PRESSURE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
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

    Ok(HumidAirSaturationPressureResult {
        p_sat: pascals(p_sat),
        warnings,
    })
}
