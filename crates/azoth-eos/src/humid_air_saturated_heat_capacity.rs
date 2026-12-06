//! `eos.humid_air_saturated_heat_capacity` - the saturated humid-air specific heat.
//!
//! Spec: `specs/calcs/eos/humid_air_saturated_heat_capacity.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram_kelvin};
use azoth_core::{Result, apply_checks};

use crate::results::HumidAirSaturatedHeatCapacityResult;
use crate::spec_gen;

/// The saturated humid-air specific heat capacity, J/(kg*K).
///
/// # Errors
/// * [`AzothError::OutOfRange`] on `T` at or below zero kelvin. Outside the fit's
///   250-300 K window the finite answer is returned with a warning.
pub fn humid_air_saturated_heat_capacity(
    t: ThermodynamicTemperature,
) -> Result<HumidAirSaturatedHeatCapacityResult> {
    let spec = &spec_gen::HUMID_AIR_SATURATED_HEAT_CAPACITY_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let temperature = t.value;
    let kilojoules = 2.14627073e3 - 3.28917768e1 * temperature
        + 1.89471075e-1 * temperature * temperature
        - 4.86290986e-4 * temperature * temperature * temperature
        + 4.69540143e-7 * temperature * temperature * temperature * temperature;

    Ok(HumidAirSaturatedHeatCapacityResult {
        heat_capacity: joules_per_kilogram_kelvin(1000.0 * kilojoules),
        warnings,
    })
}
