//! `eos.high_pressure_diffusivity` - the Riazi-Whitson correction on a base matrix.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::HighPressureDiffusivityResult;

/// The corrected binary matrix, and the correction the class applied.
///
/// The base matrix is the wrapped Hayduk-Minhas result; the correction reads the
/// phase's own density, Kay's reduced temperature and the class's pseudo-critical
/// density `sum(x M/Vc)` with the critical volume in cm3/mol.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if a vector is not one entry per component, the base
///   matrix is not square, or `x` is not a composition.
/// * [`AzothError::OutOfRange`] if `T`, `P` or `density` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn high_pressure_diffusivity(
    base_binary: &[Vec<f64>],
    t: ThermodynamicTemperature,
    p: Pressure,
    density: f64,
    x: &[f64],
    tc: &[f64],
    critical_volume: &[f64],
    molar_mass: &[f64],
) -> Result<HighPressureDiffusivityResult> {
    let spec = &model_gen::HIGH_PRESSURE_DIFFUSIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "density" => Some(density),
            _ => None,
        },
        &mut warnings,
    )?;
    let count = x.len();
    if base_binary.len() != count || base_binary.iter().any(|row| row.len() != count) {
        return Err(AzothError::invalid_input(
            "base_binary",
            "the base matrix must be one row per component, one column per component",
        ));
    }
    if [tc.len(), critical_volume.len(), molar_mass.len()]
        .iter()
        .any(|&length| length != count)
    {
        return Err(AzothError::invalid_input(
            "x",
            "every component vector must have one entry per component",
        ));
    }
    if x.iter().any(|&value| value < 0.0) || (x.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "x",
            "mole fractions must be non-negative and sum to one",
        ));
    }

    let pressure_bar = p.value / 1.0e5;
    let factor = if pressure_bar < 10.0 {
        1.0
    } else {
        let mut tc_mix = 0.0;
        let mut rho_crit_mix = 0.0;
        for index in 0..count {
            tc_mix += x[index] * tc[index];
            let vc = critical_volume[index] * 1.0e6;
            if vc > 0.0 && molar_mass[index] > 0.0 {
                rho_crit_mix += x[index] * molar_mass[index] / vc;
            }
        }
        let tr = if tc_mix > 0.0 { t.value / tc_mix } else { 1.0 };
        let rho_r = if rho_crit_mix > 0.0 {
            density / rho_crit_mix
        } else {
            1.0
        };
        if rho_r < 0.3 {
            1.0
        } else {
            let mut correction = (0.3 / rho_r).powf(1.0);
            if tr < 1.0 {
                correction *= tr.powf(0.3);
            }
            correction.clamp(0.1, 1.0)
        }
    };
    let d_binary = base_binary
        .iter()
        .map(|row| row.iter().map(|value| value * factor).collect())
        .collect();
    Ok(HighPressureDiffusivityResult {
        d_binary,
        pressure_correction_factor: factor,
        warnings,
    })
}
