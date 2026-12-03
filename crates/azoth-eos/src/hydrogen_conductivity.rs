//! `eos.hydrogen_conductivity` - the normal-hydrogen thermal conductivity.

use azoth_core::units::{ThermodynamicTemperature, watts_per_meter_kelvin};
use azoth_core::{Result, apply_checks};

use crate::results::HydrogenConductivityResult;
use crate::spec_gen;

const RHOC_H2: f64 = 31.26;
const A0: f64 = -0.002249;
const A1: f64 = 0.075188;
const A2: f64 = -0.005123;
const A3: f64 = 1.7375e-4;
const ALPHA_RHO: f64 = 0.18;

/// The normal-hydrogen thermal conductivity.
///
/// The class has no component guard; it is auto-installed only for a pure hydrogen
/// phase.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` is not positive or `density` is negative.
pub fn hydrogen_conductivity(
    t: ThermodynamicTemperature,
    density: f64,
) -> Result<HydrogenConductivityResult> {
    let spec = &spec_gen::HYDROGEN_CONDUCTIVITY_SPEC;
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
    let tau = temperature / 100.0;
    let dilute = A0 + A1 * tau + A2 * tau * tau + A3 * tau * tau * tau;
    let mut k = dilute * (1.0 + ALPHA_RHO * density / RHOC_H2);
    if k < 1.0e-10 {
        k = 1.0e-10;
    }
    Ok(HydrogenConductivityResult {
        k: watts_per_meter_kelvin(k),
        warnings,
    })
}
