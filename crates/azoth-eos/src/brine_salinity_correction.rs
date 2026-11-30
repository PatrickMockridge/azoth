//! `eos.brine_salinity_correction` - the Batzle-Wang brine/fresh ratios.
//!
//! ```text
//! rho_b = rho_f + s(0.668 + 0.44s + 1e-6(300p - 2400ps + t(80 + 3t - 3300s - 13p + 47ps)))
//! mu_b  = 0.1 + 0.333s + (1.65 + 91.9s^3) exp(-(0.42(s^0.8 - 0.17)^2 + 0.045) max(t,0)^0.8)
//! ```
//!
//! Spec: `specs/calcs/eos/brine_salinity_correction.toml`. The correlation is in
//! g/cm3, MPa and Celsius; the calc takes SI and converts at the boundary.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::results::BrineSalinityCorrectionResult;
use crate::spec_gen;

/// The Batzle-Wang fresh-water density Eq. 27a, g/cm3, temperature in Celsius.
pub(crate) fn fresh_density(t: f64, p: f64) -> f64 {
    1.0 + 1.0e-6
        * (-80.0 * t - 3.3 * t * t + 0.00175 * t * t * t + 489.0 * p - 2.0 * t * p
            + 0.016 * t * t * p
            - 1.3e-5 * t * t * t * p
            - 0.333 * p * p
            - 0.002 * t * p * p)
}

/// The Batzle-Wang brine density Eq. 27b, g/cm3.
pub(crate) fn brine_density(t: f64, p: f64, s: f64) -> f64 {
    fresh_density(t, p)
        + s * (0.668
            + 0.44 * s
            + 1.0e-6
                * (300.0 * p - 2400.0 * p * s
                    + t * (80.0 + 3.0 * t - 3300.0 * s - 13.0 * p + 47.0 * p * s)))
}

/// The Batzle-Wang brine viscosity Eq. 32, cP.
fn brine_viscosity(t: f64, s: f64) -> f64 {
    let tc = t.max(0.0);
    let shape = 0.42 * ((s.powf(0.8) - 0.17).powi(2)) + 0.045;
    0.1 + 0.333 * s + (1.65 + 91.9 * s * s * s) * (-shape * tc.powf(0.8)).exp()
}

/// The brine-to-fresh density and viscosity ratios.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] if the NaCl mass fraction leaves 0-0.35.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::brine_salinity_correction;
///
/// let r = brine_salinity_correction(kelvins(323.15), pascals(1_000_000.0), 0.05)?;
/// assert!((r.density_ratio - 1.0350516248506676).abs() < 1e-12);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn brine_salinity_correction(
    t: ThermodynamicTemperature,
    p: Pressure,
    salinity: f64,
) -> Result<BrineSalinityCorrectionResult> {
    let spec = &spec_gen::BRINE_SALINITY_CORRECTION_SPEC;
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

    let t_celsius = t.value - 273.15;
    let p_mpa = p.value / 1.0e6;
    let density_ratio = brine_density(t_celsius, p_mpa, salinity) / fresh_density(t_celsius, p_mpa);
    let viscosity_ratio = brine_viscosity(t_celsius, salinity) / brine_viscosity(t_celsius, 0.0);

    Ok(BrineSalinityCorrectionResult {
        density_ratio,
        viscosity_ratio,
        warnings,
    })
}
