//! `eos.water_conductivity` - the pure water/steam thermal conductivity.

use azoth_core::units::{ThermodynamicTemperature, watts_per_meter_kelvin};
use azoth_core::{Result, apply_checks};

use crate::results::WaterConductivityResult;
use crate::spec_gen;

const RHO_GAS_LIMIT: f64 = 25.0;
const RHO_LIQ_LIMIT: f64 = 100.0;
const STEAM_A0: f64 = 0.00153;
const STEAM_A1: f64 = 5.20e-5;
const STEAM_A2: f64 = 2.80e-8;
const LIQ_B0: f64 = -0.2758;
const LIQ_B1: f64 = 4.612e-3;
const LIQ_B2: f64 = -5.545e-6;

fn steam_conductivity(temperature: f64) -> f64 {
    STEAM_A0 + STEAM_A1 * temperature + STEAM_A2 * temperature * temperature
}

fn liquid_conductivity(temperature: f64) -> f64 {
    LIQ_B0 + LIQ_B1 * temperature + LIQ_B2 * temperature * temperature
}

/// The pure water or steam thermal conductivity.
///
/// The class selects its branch by density alone and has no component guard.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` is not positive or `density` is negative.
pub fn water_conductivity(
    t: ThermodynamicTemperature,
    density: f64,
) -> Result<WaterConductivityResult> {
    let spec = &spec_gen::WATER_CONDUCTIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "density" => Some(density),
            _ => None,
        },
        &mut warnings,
    )?;
    let temperature = t.value;
    let mut k = if density < RHO_GAS_LIMIT {
        steam_conductivity(temperature)
    } else if density > RHO_LIQ_LIMIT {
        liquid_conductivity(temperature)
    } else {
        let gas = steam_conductivity(temperature);
        let liquid = liquid_conductivity(temperature);
        let frac = (density - RHO_GAS_LIMIT) / (RHO_LIQ_LIMIT - RHO_GAS_LIMIT);
        gas + frac * (liquid - gas)
    };
    if k < 1.0e-10 {
        k = 1.0e-10;
    }
    Ok(WaterConductivityResult {
        k: watts_per_meter_kelvin(k),
        warnings,
    })
}
