//! The water saturation pressure the humid-air calcs share.
//!
//! The Wagner-Pruss liquid series above the triple point, and the two-term
//! ice-sublimation fit below it, transcribed from `HumidAir.saturationPressureWater`.
//! Spec: `specs/calcs/eos/humid_air_saturation_pressure.toml`.

/// The water critical temperature, K.
pub const CRITICAL_TEMPERATURE_K: f64 = 647.096;

/// The water critical pressure, Pa.
pub const CRITICAL_PRESSURE_PA: f64 = 22_064_000.0;

/// The triple-point temperature, K, where the liquid branch begins.
pub const TRIPLE_POINT_TEMPERATURE_K: f64 = 273.16;

/// The triple-point pressure, Pa.
const TRIPLE_POINT_PRESSURE_PA: f64 = 611.657;

/// The liquid-branch coefficients of the Wagner-Pruss series.
const LIQUID_COEFFICIENTS: [f64; 6] = [
    -7.85951783,
    1.84408259,
    -11.7866497,
    22.6807411,
    -15.9618719,
    1.80122502,
];

/// The saturation pressure of water, Pa.
///
/// The liquid series at and above [`TRIPLE_POINT_TEMPERATURE_K`], the ice fit below it.
/// At the critical point it answers [`CRITICAL_PRESSURE_PA`]. Above the critical
/// temperature the fractional power of a negative makes it `NaN`; at or below zero the
/// ice fit answers infinity for zero and `NaN` below it. The kernel refuses all three.
#[must_use]
pub fn saturation_pressure_water(temperature_k: f64) -> f64 {
    if temperature_k >= TRIPLE_POINT_TEMPERATURE_K {
        let theta = 1.0 - temperature_k / CRITICAL_TEMPERATURE_K;
        let [a1, a2, a3, a4, a5, a6] = LIQUID_COEFFICIENTS;
        let ln_p = CRITICAL_TEMPERATURE_K / temperature_k
            * (a1 * theta
                + a2 * theta.powf(1.5)
                + a3 * theta.powi(3)
                + a4 * theta.powf(3.5)
                + a5 * theta.powi(4)
                + a6 * theta.powf(7.5));
        return CRITICAL_PRESSURE_PA * ln_p.exp();
    }
    let theta = temperature_k / TRIPLE_POINT_TEMPERATURE_K;
    let ln_p = -13.928169 * (1.0 - theta.powf(-1.5)) - 34.7078238 * (1.0 - theta.powf(1.5))
        + TRIPLE_POINT_PRESSURE_PA.ln();
    ln_p.exp()
}

/// The molar-mass ratio `M_w/M_da` the humidity-ratio relations use.
pub const EPSILON: f64 = 0.621_945;
