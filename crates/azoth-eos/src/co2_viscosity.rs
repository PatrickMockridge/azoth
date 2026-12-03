//! `eos.co2_viscosity` - the pure-CO2 background viscosity of Laesecke and Muzny.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::Co2ViscosityResult;
use crate::spec_gen;

const MOLAR_MASS: f64 = 0.044_009_5;
const GAS_CONSTANT: f64 = 8.314_462_618;
const TRIPLE_TEMPERATURE: f64 = 216.592;
const TRIPLE_LIQUID_DENSITY: f64 = 1178.53;
const ENERGY_SCALE: f64 = 200.76;
const LENGTH_SCALE: f64 = 0.378_421e-9;
/// The dimensionless-to-mass-density virial coefficient.
const VIRIAL_SCALE: f64 = 6.022_140_76e23 * LENGTH_SCALE * LENGTH_SCALE * LENGTH_SCALE / MOLAR_MASS;

/// The dilute-gas viscosity, equation 4 of the 2017 paper.
fn dilute_viscosity(temperature: f64) -> f64 {
    let cube_root = temperature.cbrt();
    let sixth_root = cube_root.sqrt();
    let square_root = temperature.sqrt();
    let denominator = 1749.354893188350 - 369.069300007128 * sixth_root
        + 5423856.34887691 * (-2.21283852168356 * cube_root).exp()
        + (-269503.247933569 + 73145.021531826 * cube_root) * (-cube_root).exp()
        + 5.34368649509278 * square_root;
    0.0010055 * square_root / denominator
}

/// The pure-CO2 background dynamic viscosity.
///
/// The density is the flashed phase's; an invalid one is refused rather than recovered,
/// which is the id's input contract.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component` is not CO2.
/// * [`AzothError::OutOfRange`] if `T` is outside 100-2000 K, `P` is not positive, or
///   `density` is outside `(0, 1e6]` kg/m3.
pub fn co2_viscosity(
    component: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
    density: f64,
) -> Result<Co2ViscosityResult> {
    let spec = &spec_gen::CO2_VISCOSITY_SPEC;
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
    if !component.eq_ignore_ascii_case("CO2") {
        return Err(AzothError::invalid_input(
            "component",
            format!("`{component}` is not CO2; the CO2 viscosity model supports pure CO2 only"),
        ));
    }
    let rho = density;
    if !rho.is_finite() || rho <= 0.0 {
        return Err(AzothError::invalid_input(
            "density",
            "the CO2 viscosity needs a finite positive mass density",
        ));
    }

    let dilute = dilute_viscosity(t.value);
    let u = (ENERGY_SCALE / t.value).powf(0.25);
    let u2 = u * u;
    let u4 = u2 * u2;
    let u10 = u4 * u4 * u2;
    let u22 = u10 * u10 * u2;
    let reduced_virial = -19.572881
        + u * (219.73999
            + u * (-1015.3226
                + u * (2471.0125 + u * (-3375.1717 + u * (2491.6597 - u * 787.26086)))))
        + 14.085455 * u10
        - 0.34664158 * u22;
    let initial_density = dilute * VIRIAL_SCALE * reduced_virial * rho;
    let reduced_temperature = t.value / TRIPLE_TEMPERATURE;
    let reduced_density = rho / TRIPLE_LIQUID_DENSITY;
    let density_squared = reduced_density * reduced_density;
    let residual_scale = TRIPLE_LIQUID_DENSITY.powf(2.0 / 3.0)
        * (GAS_CONSTANT * TRIPLE_TEMPERATURE).sqrt()
        / (MOLAR_MASS.powf(1.0 / 6.0) * 84446887.43579945);
    let residual = residual_scale
        * (0.360603235428487 * reduced_temperature * density_squared * reduced_density
            + (density_squared + reduced_density.powf(8.06282737481277))
                / (reduced_temperature - 0.121550806591497));
    let mu = dilute + initial_density + residual;
    if !mu.is_finite() || mu <= 0.0 {
        return Err(AzothError::invalid_input(
            "density",
            "the CO2 viscosity parameters produce a nonfinite or nonpositive result",
        ));
    }
    Ok(Co2ViscosityResult {
        mu: pascal_seconds(mu),
        warnings,
    })
}
