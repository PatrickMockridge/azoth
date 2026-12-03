//! `eos.wilke_lee_diffusivity` - the Wilke-Lee gas pair diffusivity.

use azoth_core::units::{Pressure, ThermodynamicTemperature, square_meters_per_second};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::WilkeLeeDiffusivityResult;
use crate::spec_gen;

/// The pair's binary diffusion coefficient, Wilke-Lee's modification of Chapman-Enskog.
///
/// The pressure is NeqSim's bara where the published form names atmospheres; the unit
/// gap is carried. The diameter is the pair's in metres and the molar mass in kg/mol.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the diameter, energy or molar mass is not positive.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn wilke_lee_diffusivity(
    lj_energy: f64,
    lj_diameter: f64,
    pair_molar_mass: f64,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<WilkeLeeDiffusivityResult> {
    let spec = &spec_gen::WILKE_LEE_DIFFUSIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "lj_diameter" => Some(lj_diameter),
            _ => None,
        },
        &mut warnings,
    )?;
    if !(lj_energy > 0.0 && lj_diameter > 0.0 && pair_molar_mass > 0.0) {
        return Err(AzothError::invalid_input(
            "lj_energy",
            "the pair needs a positive Lennard-Jones energy, diameter and molar mass",
        ));
    }
    let diameter_angstrom = lj_diameter * 1.0e10;
    let molar_mass_g = pair_molar_mass * 1000.0;
    let temperature = t.value;
    let pressure = p.value / 1.0e5; // bara, as the class reads it
    let t_b = temperature / lj_energy;
    let collision_integral = 1.06036 / t_b.powf(0.15610)
        + 0.19300 / (0.47635 * t_b).exp()
        + 1.03587 / (1.52996 * t_b).exp()
        + 1.76474 / (3.89411 * t_b).exp();
    let coefficient = (3.03 - 0.98 / molar_mass_g.sqrt()) * 1.0e-3 * temperature.powf(1.5)
        / (pressure * molar_mass_g.sqrt() * diameter_angstrom.powi(2) * collision_integral);
    Ok(WilkeLeeDiffusivityResult {
        d: square_meters_per_second(coefficient * 1.0e-4),
        warnings,
    })
}
