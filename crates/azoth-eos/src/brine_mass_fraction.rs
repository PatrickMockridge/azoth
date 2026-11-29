//! `eos.brine_mass_fraction` - a salt concentration inverted to a NaCl mass fraction.
//!
//! ```text
//! s = c / rho_b(T,P,s), fixed point from s0 = c / rho_f(T,P)
//! ```
//!
//! Spec: `specs/calcs/eos/brine_mass_fraction.toml`. The concentration is kg per cubic
//! metre of solution; the correlation is evaluated in g/cm3, MPa and Celsius.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::brine_salinity_correction::{brine_density, fresh_density};
use crate::results::BrineMassFractionResult;
use crate::spec_gen;

/// The NaCl mass fraction of a concentration, by the class's fixed point.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] for a negative concentration or a result
///   above the 0.35 mass fraction the correlation admits.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::brine_mass_fraction;
///
/// let r = brine_mass_fraction(35.0, kelvins(298.15), pascals(101_325.0))?;
/// assert!((r.mass_fraction - 0.03433064412073336).abs() < 1e-12);
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn brine_mass_fraction(
    concentration: f64,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<BrineMassFractionResult> {
    let spec = &spec_gen::BRINE_MASS_FRACTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "concentration" => Some(concentration),
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let grams_per_cm3 = concentration * 1.0e-3;
    let t_celsius = t.value - 273.15;
    let p_mpa = p.value / 1.0e6;
    let mut salinity = grams_per_cm3 / fresh_density(t_celsius, p_mpa);
    for _ in 0..50 {
        let next = grams_per_cm3 / brine_density(t_celsius, p_mpa, salinity);
        let converged = (next - salinity).abs() < 1.0e-12;
        salinity = next;
        if converged {
            break;
        }
    }
    if !salinity.is_finite() || salinity > 0.35 {
        return Err(AzothError::out_of_range(
            "mass_fraction",
            salinity,
            "the concentration inverts above the class's 0.35 NaCl mass-fraction limit",
        ));
    }

    apply_checks(
        spec.derived_checks(),
        |name| (name == "mass_fraction").then_some(salinity),
        &mut warnings,
    )?;

    Ok(BrineMassFractionResult {
        mass_fraction: salinity,
        warnings,
    })
}
