//! `eos.co2_conductivity` - the pure-CO2 thermal conductivity polynomial.

use azoth_core::units::{ThermodynamicTemperature, watts_per_meter_kelvin};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::Co2ConductivityResult;
use crate::spec_gen;

/// The class's fifteen coefficients.
const COEFFICIENTS: [f64; 15] = [
    -1.70653834e-06,
    -5.03800651e-05,
    6.23697410e-04,
    9.09038459e-07,
    -5.45907442e-06,
    9.77177861e-07,
    -2.73923936e-09,
    1.61311567e-08,
    -1.16449736e-09,
    -1.51624815e-09,
    2.98898239e-12,
    -1.60039050e-11,
    -1.39252024e-12,
    2.06650460e-12,
    4.96560727e-13,
];

/// The pure-CO2 thermal conductivity.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not CO2.
/// * [`AzothError::OutOfRange`] if `T` is not positive or `density` is outside
///   `(0, 1e6]`.
pub fn co2_conductivity(
    component: &str,
    t: ThermodynamicTemperature,
    density: f64,
) -> Result<Co2ConductivityResult> {
    let spec = &spec_gen::CO2_CONDUCTIVITY_SPEC;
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
    if !component.eq_ignore_ascii_case("CO2") {
        return Err(AzothError::invalid_input(
            "component",
            format!("`{component}` is not CO2; the CO2 conductivity model supports pure CO2 only"),
        ));
    }
    if !density.is_finite() || density <= 0.0 {
        return Err(AzothError::invalid_input(
            "density",
            "the CO2 conductivity needs a finite positive mass density",
        ));
    }
    let temperature = t.value;
    let c = &COEFFICIENTS;
    let k = c[0]
        + c[1] * temperature
        + c[2] * density
        + c[3] * temperature.powi(2)
        + c[4] * temperature * density
        + c[5] * density.powi(2)
        + c[6] * temperature.powi(3)
        + c[7] * temperature.powi(2) * density
        + c[8] * temperature * density.powi(2)
        + c[9] * density.powi(3)
        + c[10] * temperature.powi(4)
        + c[11] * temperature.powi(3) * density
        + c[12] * temperature.powi(2) * density.powi(2)
        + c[13] * temperature * density.powi(3)
        + c[14] * density.powi(4);
    Ok(Co2ConductivityResult {
        k: watts_per_meter_kelvin(k),
        warnings,
    })
}
