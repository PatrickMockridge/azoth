//! `eos.cooling_water_transport` - liquid water and seawater viscosity and conductivity.
//!
//! ```text
//! rho_w = 1/v_IF97(T,P)
//! mu    = mu_w(T,rho_w) (1 + a(T) s + b(T) s^2)
//! lambda = lambda_w(T,rho_w) + Delta_lambda(T,p,s)
//! ```
//!
//! Spec: `specs/calcs/eos/cooling_water_transport.toml`. The background functions
//! are IAPWS R12-08/R15-11 without critical enhancement, the multiplier is Sharqawy
//! et al. (2010), and the increment is IAPWS G10-15.

use azoth_core::AzothError;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, kilograms_per_cubic_meter, pascal_seconds,
    watts_per_meter_kelvin,
};
use azoth_core::{Result, apply_checks};

use crate::iapws_if97;
use crate::results::CoolingWaterTransportResult;
use crate::spec_gen;

/// IAPWS R12-08 Table 2: `(temperature exponent, density exponent, coefficient)`.
const VISCOSITY: [(i32, i32, f64); 21] = [
    (0, 0, 0.520094),
    (1, 0, 0.0850895),
    (2, 0, -1.08374),
    (3, 0, -0.289555),
    (0, 1, 0.222531),
    (1, 1, 0.999115),
    (2, 1, 1.88797),
    (3, 1, 1.26613),
    (5, 1, 0.120573),
    (0, 2, -0.281378),
    (1, 2, -0.906851),
    (2, 2, -0.772479),
    (3, 2, -0.489837),
    (4, 2, -0.257040),
    (0, 3, 0.161913),
    (1, 3, 0.257399),
    (0, 4, -0.0325372),
    (3, 4, 0.0698452),
    (4, 5, 0.00872102),
    (3, 6, -0.00435673),
    (5, 6, -0.000593264),
];

/// IAPWS R15-11 Table 2: rows are temperature exponents, columns density exponents.
const CONDUCTIVITY: [[f64; 6]; 5] = [
    [
        1.60397357,
        -0.646013523,
        0.111443906,
        0.102997357,
        -0.0504123634,
        0.00609859258,
    ],
    [
        2.33771842,
        -2.78843778,
        1.53616167,
        -0.463045512,
        0.0832827019,
        -0.00719201245,
    ],
    [
        2.19650529,
        -4.54580785,
        3.55777244,
        -1.40944978,
        0.275418278,
        -0.0205938816,
    ],
    [
        -1.21051378,
        1.60812989,
        -0.621178141,
        0.0716373224,
        0.0,
        0.0,
    ],
    [
        -2.7203370,
        4.57586331,
        -3.18369245,
        1.1168348,
        -0.19268305,
        0.012913842,
    ],
];

/// The IAPWS R12-08 background viscosity, Pa*s, no critical enhancement.
fn water_viscosity(temperature: f64, density: f64) -> f64 {
    let t = temperature / 647.096;
    let r = density / 322.0;
    let dilute =
        100.0 * t.sqrt() / (1.67752 + 2.20462 / t + 0.6366564 / (t * t) - 0.241605 / (t * t * t));
    let mut sum = 0.0;
    for &(i, j, n) in &VISCOSITY {
        sum += n * (1.0 / t - 1.0).powi(i) * (r - 1.0).powi(j);
    }
    dilute * (r * sum).exp() * 1.0e-6
}

/// The IAPWS R15-11 background conductivity, W/(m*K), no critical enhancement.
fn water_conductivity(temperature: f64, density: f64) -> f64 {
    let t = temperature / 647.096;
    let r = density / 322.0;
    let dilute = t.sqrt()
        / (0.002443221 + 0.01323095 / t + 0.006770357 / (t * t) - 0.003454586 / (t * t * t)
            + 0.0004096266 / (t * t * t * t));
    let mut sum = 0.0;
    for (i, row) in CONDUCTIVITY.iter().enumerate() {
        for (j, n) in row.iter().enumerate() {
            sum += n * (1.0 / t - 1.0).powi(i as i32) * (r - 1.0).powi(j as i32);
        }
    }
    dilute * (r * sum).exp() * 1.0e-3
}

/// The IAPWS G10-15 saline conductivity increment, W/(m*K), salinity in g/kg.
fn conductivity_increment(temperature: f64, pressure_mpa: f64, salinity_g_per_kg: f64) -> f64 {
    let t = temperature - 273.15;
    let a = (-7.180891e-5 + 1.831971e-7 * pressure_mpa)
        * ((1.048077e-3 - 4.494722e-6 * pressure_mpa) * t).exp();
    let b = (0.1463375 + 9.208586e-4 * pressure_mpa)
        * ((-3.086908e-3 + 1.798489e-5 * pressure_mpa) * t).exp();
    a * salinity_g_per_kg.powf(1.0 + b)
}

/// The cooling-water and seawater viscosity and thermal conductivity.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] outside the cooling envelope, for a
///   non-finite input, or when the IF97 reference density leaves 900-1200 kg/m3.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::cooling_water_transport;
///
/// let r = cooling_water_transport(kelvins(288.15), pascals(300_000.0), 0.035)?;
/// assert!((r.viscosity.value - 0.0012195634270031502).abs() < 1e-15);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn cooling_water_transport(
    t: ThermodynamicTemperature,
    p: Pressure,
    salinity: f64,
) -> Result<CoolingWaterTransportResult> {
    let spec = &spec_gen::COOLING_WATER_TRANSPORT_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "salinity" => Some(salinity),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_mpa = p.value / 1.0e6;
    let density = 1.0 / iapws_if97::properties(pressure_mpa, t.value).v;
    if !(900.0..=1200.0).contains(&density) {
        return Err(AzothError::out_of_range(
            "reference_water_density",
            density,
            "the class's waterViscosity/waterConductivity envelopes require 900-1200 kg/m3",
        ));
    }

    let t_celsius = t.value - 273.15;
    let a = 1.540913604 + 0.019981117208 * t_celsius - 9.5203865864e-5 * t_celsius * t_celsius;
    let b = 7.9739318223 - 0.075614568881 * t_celsius + 4.7237011074e-4 * t_celsius * t_celsius;
    let salinity_g_per_kg = salinity * 1000.0;
    let viscosity =
        water_viscosity(t.value, density) * (1.0 + a * salinity + b * salinity * salinity);
    let thermal_conductivity = water_conductivity(t.value, density)
        + conductivity_increment(t.value, pressure_mpa, salinity_g_per_kg);

    Ok(CoolingWaterTransportResult {
        viscosity: pascal_seconds(viscosity),
        thermal_conductivity: watts_per_meter_kelvin(thermal_conductivity),
        reference_water_density: kilograms_per_cubic_meter(density),
        warnings,
    })
}
