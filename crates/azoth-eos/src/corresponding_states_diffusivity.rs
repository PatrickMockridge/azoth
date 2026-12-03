//! `eos.corresponding_states_diffusivity` - the corresponding-states pair diffusivity.

use azoth_core::units::{Pressure, ThermodynamicTemperature, square_meters_per_second};
use azoth_core::{AzothError, Result, apply_checks};

use crate::lbc_viscosity::ViscosityPhase;
use crate::results::CorrespondingStatesDiffusivityResult;
use crate::spec_gen;

/// The pair's limiting binary diffusion coefficient.
///
/// Only a `liquid` phase takes the liquid branch; every other kind takes the class's
/// `1.8e-5/P` gas fallback with the pressure in bara.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the viscosity, a density or a molar mass is not
///   positive.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn corresponding_states_diffusivity(
    eta: f64,
    normal_liquid_density_i: f64,
    molar_mass_i: f64,
    normal_liquid_density_j: f64,
    molar_mass_j: f64,
    t: ThermodynamicTemperature,
    p: Pressure,
    phase_type: ViscosityPhase,
) -> Result<CorrespondingStatesDiffusivityResult> {
    let spec = &spec_gen::CORRESPONDING_STATES_DIFFUSIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if !(eta > 0.0
        && normal_liquid_density_i > 0.0
        && molar_mass_i > 0.0
        && normal_liquid_density_j > 0.0
        && molar_mass_j > 0.0)
    {
        return Err(AzothError::invalid_input(
            "eta",
            "the pair needs positive viscosity, normal liquid densities and molar masses",
        ));
    }
    let d = if phase_type == ViscosityPhase::Liquid {
        1.0e-4
            * 9.89e-8
            * (eta * 1.0e3).powf(-0.907)
            * (molar_mass_i * 1.0e6 / normal_liquid_density_i).powf(-0.45)
            * (molar_mass_j * 1.0e6 / normal_liquid_density_j).powf(0.265)
            * t.value
    } else {
        1.8e-5 / (p.value / 1.0e5)
    };
    Ok(CorrespondingStatesDiffusivityResult {
        d: square_meters_per_second(d),
        warnings,
    })
}
