//! `eos.amine_diffusivity` - the aqueous amine effective diffusivities.

use azoth_core::units::{ThermodynamicTemperature, square_meters_per_second};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::AmineDiffusivityResult;

/// The two state-only coefficients and the matrix the class builds.
///
/// The class's Siddiqi-Lucas super call does not reach these outputs: the matrix is
/// overwritten and the two coefficients are functions of `T`, density, composition,
/// molar mass and viscosity alone.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `x` is not a composition, an index is out of
///   range, or a coefficient is not finite.
/// * [`AzothError::OutOfRange`] if `T`, `density` or `viscosity` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn amine_diffusivity(
    t: ThermodynamicTemperature,
    density: f64,
    molar_mass: f64,
    x: &[f64],
    viscosity: f64,
    mdea_index: usize,
    mdea_ion_index: usize,
    co2_index: usize,
) -> Result<AmineDiffusivityResult> {
    let spec = &model_gen::AMINE_DIFFUSIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "density" => Some(density),
            "viscosity" => Some(viscosity),
            _ => None,
        },
        &mut warnings,
    )?;
    let count = x.len();
    if [mdea_index, mdea_ion_index, co2_index]
        .iter()
        .any(|&index| index >= count)
    {
        return Err(AzothError::invalid_input(
            "mdea_index",
            "the component indices must be inside the composition",
        ));
    }
    if x.iter().any(|&value| value < 0.0) || (x.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "x",
            "mole fractions must be non-negative and sum to one",
        ));
    }
    if !(molar_mass.is_finite() && molar_mass > 0.0) {
        return Err(AzothError::invalid_input(
            "molar_mass",
            "the mixture molar mass must be positive",
        ));
    }
    let temperature = t.value;
    let mol_cons_mdea = (x[mdea_index] + x[mdea_ion_index]) * density / molar_mass;
    let co2_water = 0.03389 * (-2213.7 / temperature).exp() * 1.0e-4;
    let n2o_water = 0.03168 * (-2209.4 / temperature).exp() * 1.0e-4;
    let n2o_amine = 5.533e-8 * temperature / viscosity.powf(0.545) * 1.0e-4;
    let d_co2 = n2o_amine * co2_water / n2o_water;
    let d_mdea = 0.0207 * (-2360.7 / temperature - 24.727e-5 * mol_cons_mdea).exp() * 1.0e-4;
    if !d_co2.is_finite() || !d_mdea.is_finite() {
        return Err(AzothError::invalid_input(
            "viscosity",
            "the amine coefficients are not finite",
        ));
    }
    let d_binary = (0..count)
        .map(|row| {
            let value = if row == mdea_index { d_mdea } else { d_co2 };
            vec![value; count]
        })
        .collect();
    Ok(AmineDiffusivityResult {
        d_co2: square_meters_per_second(d_co2),
        d_mdea: square_meters_per_second(d_mdea),
        d_binary,
        warnings,
    })
}
