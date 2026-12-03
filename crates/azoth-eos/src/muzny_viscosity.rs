//! `eos.muzny_viscosity` - normal-hydrogen viscosity from the Muzny correlation.

use azoth_core::units::{ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::MuznyViscosityResult;
use crate::spec_gen;

/// The class's constants.
const TC: f64 = 33.145;
const RHO_SC: f64 = 90.909_090_909;
/// The class's molar mass in g/mol.
const MOLAR_MASS_G: f64 = 2.015_88;
const SIGMA: f64 = 0.297;
const EPSILON_KB: f64 = 30.41;
const A: [f64; 5] = [
    2.096_30e-1,
    -4.552_74e-1,
    1.436_02e-1,
    -3.353_25e-2,
    2.769_81e-3,
];
const B: [f64; 7] = [-0.1870, 2.4871, 3.7151, -11.0972, 9.0965, -3.8292, 0.5166];
const C: [f64; 7] = [
    0.0,
    6.434_496_73,
    4.563_340_68e-2,
    2.327_978_68e-1,
    9.583_261_20e-1,
    1.279_411_89e-1,
    3.635_765_95e-1,
];

/// The base Muzny evaluate, in Pa*s before the class's micropoise conversion.
pub(crate) fn muzny_base(temperature: f64, density: f64) -> f64 {
    let tr = temperature / TC;
    let rho_r = density / RHO_SC;
    let t_star = temperature / EPSILON_KB;
    let log_t = t_star.ln();
    let mut sstar = 0.0;
    for (i, coefficient) in A.iter().enumerate() {
        sstar += coefficient * log_t.powi(i as i32);
    }
    let sstar = sstar.exp();
    let mut bstar_eta = 0.0;
    for (i, coefficient) in B.iter().enumerate() {
        bstar_eta += coefficient * t_star.powi(-(i as i32));
    }
    let b_eta = bstar_eta * SIGMA.powi(3);
    let eta0 = 0.021357 * (MOLAR_MASS_G * temperature).sqrt() / (SIGMA.powi(2) * sstar);
    let eta1 = b_eta * eta0;
    eta0 + eta1 * density
        + C[1]
            * rho_r.powi(2)
            * (C[2] * tr + C[3] / tr + (C[4] * rho_r.powi(2)) / (C[5] + tr) + C[6] * rho_r.powi(6))
                .exp()
}

/// The normal-hydrogen viscosity, from the Muzny 2009 correlation.
///
/// The density is the Leachman hydrogen density, which the class reads with
/// `getDensity_Leachman()` rather than the phase's cubic density.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not hydrogen.
/// * [`AzothError::OutOfRange`] if `T` is not positive or the density is negative.
pub fn muzny_viscosity(
    component: &str,
    t: ThermodynamicTemperature,
    density_leachman: f64,
) -> Result<MuznyViscosityResult> {
    let spec = &spec_gen::MUZNY_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "density_leachman" => Some(density_leachman),
            _ => None,
        },
        &mut warnings,
    )?;
    if !component.eq_ignore_ascii_case("hydrogen") {
        return Err(AzothError::invalid_input(
            "component",
            format!("`{component}` is not hydrogen; Muzny viscosity supports pure hydrogen only"),
        ));
    }
    let eta = muzny_base(t.value, density_leachman);
    Ok(MuznyViscosityResult {
        mu: pascal_seconds(eta * 1.0e-6),
        warnings,
    })
}
