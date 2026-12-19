//! `eos.methane_bwr32_phase` - NeqSim's 32-coefficient methane BWR pressure-density
//! relation and its two-guess secant solver.
//!
//! Spec: `specs/models/eos/methane_bwr32_phase.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, moles_per_cubic_meter, pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::MethaneBwr32PhaseResult;

const GAMMA: f64 = 0.0096;
const R_L_BAR: f64 = 0.082_056_16;
const N: [f64; 32] = [
    -1.84e-2,
    1.051_016_206,
    1.61e1,
    8.48e2,
    -4.27e4,
    7.66e-4,
    -4.84e-1,
    8.52e1,
    -1.66e4,
    -3.75e-5,
    2.86e-2,
    -2.868_528_597,
    1.19e-4,
    -8.53e-3,
    3.836_506_384,
    2.50e-5,
    5.80e-6,
    -7.16e-3,
    1.26e-4,
    2.22e4,
    -1.48e6,
    5.05e1,
    1.64e6,
    2.13e-1,
    3.78e1,
    -1.19e-5,
    -3.16e1,
    -4.10e-6,
    1.49e-3,
    3.15e-9,
    -2.17e-6,
    2.40e-5,
];

fn calc_pressure(density_mol_per_l: f64, temperature: f64) -> f64 {
    let rho = density_mol_per_l;
    let t = temperature;
    let exponential = (-GAMMA * rho * rho).exp();
    rho * R_L_BAR * t
        + rho * rho * (N[0] * t + N[1] * t.sqrt() + N[2] + N[3] / t + N[4] / (t * t))
        + rho.powi(3) * (N[5] * t + N[6] + N[7] / t + N[8] / (t * t))
        + rho.powi(4) * (N[9] * t + N[10] + N[11] / t)
        + rho.powi(5) * N[12]
        + rho.powi(6) * (N[13] / t + N[14] / (t * t))
        + rho.powi(7) * N[15] / t
        + rho.powi(8) * (N[16] / t + N[17] / (t * t))
        + rho.powi(9) * N[18] / (t * t)
        + rho.powi(3) * (N[19] / (t * t) + N[20] / t.powi(3)) * exponential
        + rho.powi(5) * (N[21] / (t * t) + N[22] / t.powi(4)) * exponential
        + rho.powi(7) * (N[23] / (t * t) + N[24] / t.powi(3)) * exponential
        + rho.powi(9) * (N[25] / (t * t) + N[26] / t.powi(4)) * exponential
        + rho.powi(11) * (N[27] / (t * t) + N[28] / t.powi(3)) * exponential
        + rho.powi(13) * (N[29] / (t * t) + N[30] / t.powi(3) + N[31] / t.powi(4)) * exponential
        + 0.01325
}

fn solve_density(pressure_bar: f64, temperature: f64, liquid: bool) -> Result<f64> {
    let mut density = if liquid { 1.0 } else { 0.04 };
    let mut error = 0.0;
    let mut old_error = 1.0;
    let mut old_density = 1.0;
    let mut derivative: f64 = 0.0;
    for iteration in 0..200 {
        if iteration < 3 {
            density -= error / 1000.0;
        } else {
            density -= error / derivative;
        }
        let current_density = density;
        error = calc_pressure(current_density, temperature) - pressure_bar;
        derivative = (error - old_error) / (current_density - old_density);
        old_error = error;
        old_density = current_density;
        if error.abs() <= 1.0e-10 {
            if density.is_finite() && density > 0.0 {
                return Ok(density);
            }
            break;
        }
        if !density.is_finite() {
            break;
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: 200,
        residual: error,
        tolerance: 1.0e-10,
    })
}

/// The methane BWR32 density and pressure at a temperature, pressure and solver flag.
///
/// # Errors
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
/// * [`AzothError::InvalidInput`] if `root` is neither `gas` nor `liquid`.
/// * [`AzothError::SolverNotConverged`] if the class's secant iteration does not close.
#[allow(non_snake_case)]
pub fn methane_bwr32_phase(
    T: ThermodynamicTemperature,
    P: Pressure,
    root: &str,
) -> Result<MethaneBwr32PhaseResult> {
    let spec = &model_gen::METHANE_BWR32_PHASE_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let liquid = match root {
        "liquid" => true,
        "gas" => false,
        other => {
            return Err(AzothError::invalid_input(
                "root",
                format!("is {other:?}; the flags this model has are `gas` and `liquid`"),
            ));
        }
    };
    let pressure_bar = P.value / 1.0e5;
    let density_mol_per_l = solve_density(pressure_bar, T.value, liquid)?;
    let pressure = calc_pressure(density_mol_per_l, T.value);
    let z = pressure / (density_mol_per_l * R_L_BAR * T.value);
    let rho = density_mol_per_l * 1000.0;

    Ok(MethaneBwr32PhaseResult {
        z_factor: z,
        molar_density: moles_per_cubic_meter(rho),
        molar_volume: cubic_meters_per_mole(1.0 / rho),
        pressure: pascals(pressure * 1.0e5),
        warnings,
    })
}
