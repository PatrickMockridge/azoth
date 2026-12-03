//! `eos.muzny_mod_viscosity` - normal-hydrogen viscosity from the modified Muzny
//! correlation, with the class's A/B/C corrections.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::muzny_viscosity::muzny_base;
use crate::results::MuznyModViscosityResult;
use crate::spec_gen;

/// The normal-hydrogen viscosity, with the class's pressure-dependent corrections.
///
/// The class reads `getPressure() / 10` as MPa; the input is SI Pa, so the kernel
/// divides by 1e6.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not hydrogen.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive, or the density is negative.
pub fn muzny_mod_viscosity(
    component: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
    density_leachman: f64,
) -> Result<MuznyModViscosityResult> {
    let spec = &spec_gen::MUZNY_MOD_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "density_leachman" => Some(density_leachman),
            _ => None,
        },
        &mut warnings,
    )?;
    if !component.eq_ignore_ascii_case("hydrogen") {
        return Err(AzothError::invalid_input(
            "component",
            format!("`{component}` is not hydrogen; Muzny viscosity supports pure hydrogen only"),
        ));
    }
    let temperature = t.value;
    let pressure = p.value / 1.0e6; // Pa -> MPa, the class's bara/10
    let eta = muzny_base(temperature, density_leachman);

    let a = 0.002 * pressure * (405.0 / temperature).powf(4.6)
        + 0.173 * (1.0 + 0.05 / (1.0 + (-0.5 * (pressure - 20.0)).exp()));
    let b = 0.13 * (1.0 / (1.0 + (0.5 * (temperature - 405.0)).exp()))
        + 0.1
            * (1.0 / (1.0 + (-0.05 * (temperature - 390.0)).exp()))
            * (1.0 + 2.0 / (1.0 + (0.9 * (pressure - 17.0)).exp()));
    let c = 0.5
        * (1.0 - 1.0 / (1.0 + (1.0 * (temperature - 355.0)).exp()))
        * (1.0 - 1.0 / (1.0 + (-0.3 * (pressure - 10.0)).exp()))
        * (temperature / 600.0).powf(2.5)
        - 0.15
            * (1.0 - 1.0 / (1.0 + (0.8 * (pressure - 19.0)).exp()))
            * (420.0 / temperature)
            * (1.0 - 1.0 / (1.0 + (1.0 * (temperature - 415.0)).exp()));
    Ok(MuznyModViscosityResult {
        mu: pascal_seconds((eta - a + b - c) * 1.0e-6),
        warnings,
    })
}
