//! `eos.chung_dense_conductivity` - the Chung dense-fluid thermal conductivity.

use azoth_core::units::{ThermodynamicTemperature, watts_per_meter_kelvin};
use azoth_core::{AzothError, Result, apply_checks};

use crate::model_gen;
use crate::results::ChungDenseConductivityResult;

/// The gas constant of the class, J/(mol*K).
const R: f64 = 8.314_462_1;
/// The original Chung conductivity coefficients, `[constant, acentric, dipole, association]`.
const COEFFICIENTS: [[f64; 4]; 7] = [
    [2.41657, 0.74824, -0.91858, 121.721],
    [-0.50924, -1.50936, -49.9912, 69.9834],
    [6.61069, 5.62073, 64.7599, 27.0389],
    [14.5425, -8.91387, -5.63794, 74.3435],
    [0.79274, 0.82019, -0.69369, 6.31734],
    [-5.8634, 12.8005, 9.58926, -65.5292],
    [81.171, 114.158, -60.841, 466.775],
];

/// The pure/conformal Chung conductivity, the class's static `calculateConductivity`.
#[allow(clippy::too_many_arguments)]
fn calculate_conductivity(
    temperature: f64,
    molar_density: f64,
    molar_mass: f64,
    critical_temperature: f64,
    critical_volume: f64,
    acentric: f64,
    ideal_gas_cv: f64,
    dipole: f64,
    association: f64,
) -> Result<f64> {
    if !(temperature > 0.0
        && molar_mass > 0.0
        && critical_temperature > 0.0
        && critical_volume > 0.0
        && ideal_gas_cv > 0.0)
    {
        return Err(AzothError::invalid_input(
            "components",
            "Chung requires finite positive temperature, molar mass, Tc, Vc and Cv0",
        ));
    }
    if !molar_density.is_finite()
        || molar_density < 0.0
        || !acentric.is_finite()
        || association < 0.0
    {
        return Err(AzothError::invalid_input(
            "density",
            "invalid Chung density or transport parameter",
        ));
    }
    let tr = temperature / critical_temperature;
    let t_star = 1.2593 * tr;
    if !(0.3..=100.0).contains(&t_star) {
        return Err(AzothError::invalid_input(
            "T",
            format!("Chung collision integral requires 0.3 <= T* <= 100, got T* = {t_star}"),
        ));
    }
    let y = molar_density * 1.0e-6 * critical_volume / 6.0;
    if y >= 1.0 {
        return Err(AzothError::invalid_input(
            "density",
            format!("Chung packing fraction must be below one, got {y}"),
        ));
    }
    let reduced_dipole = 131.3 * dipole / (critical_volume * critical_temperature).sqrt();
    let dipole4 = reduced_dipole.powi(4);
    let fc = 1.0 - 0.2756 * acentric + 0.059035 * dipole4 + association;
    let collision_integral = 1.16145 * t_star.powf(-0.14874)
        + 0.52487 * (-0.77320 * t_star).exp()
        + 2.16178 * (-2.43787 * t_star).exp();
    let volume_power = critical_volume.powf(2.0 / 3.0);
    let dilute_viscosity = 40.785e-7 * fc * (1000.0 * molar_mass * temperature).sqrt()
        / (volume_power * collision_integral);
    let alpha = ideal_gas_cv / R - 1.5;
    let beta = 0.7862 - 0.7109 * acentric + 1.3168 * acentric * acentric;
    let z = 2.0 + 10.5 * tr * tr;
    #[allow(clippy::approx_constant)] // The class writes 0.6366, not FRAC_2_PI.
    let psi = 1.0
        + alpha * (0.215 + 0.28288 * alpha - 1.061 * beta + 0.26665 * z)
            / (0.6366 + beta * z + 1.061 * alpha * beta);
    let mut b = [0.0; 7];
    for (index, coefficient) in COEFFICIENTS.iter().enumerate() {
        b[index] = coefficient[0]
            + coefficient[1] * acentric
            + coefficient[2] * dipole4
            + coefficient[3] * association;
    }
    let g1 = (1.0 - 0.5 * y) / (1.0 - y).powi(3);
    let exponential_ratio = if y == 0.0 {
        b[3]
    } else {
        -((-b[3] * y).exp_m1()) / y
    };
    let h2 = (b[0] * exponential_ratio + b[1] * g1 * (b[4] * y).exp() + b[2] * g1)
        / (b[0] * b[3] + b[1] + b[2]);
    if !h2.is_finite() || h2 <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "Chung H2 is not positive",
        ));
    }
    let q = 3.586e-3 * (critical_temperature / molar_mass).sqrt() / volume_power;
    let result = 31.2 * dilute_viscosity * psi / molar_mass * (1.0 / h2 + b[5] * y)
        + q * b[6] * y * y * tr.sqrt() * h2;
    if !result.is_finite() || result <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "Chung conductivity is not positive",
        ));
    }
    Ok(result)
}

/// The dense-fluid thermal conductivity of a phase, by the class's conformal mixing.
///
/// The vectors are the phase's own; the density is the phase's mass density and the
/// molar density divides it by the actual mixture molar mass.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the vectors differ in length, `x` is not a
///   composition, or the Chung guards fail.
/// * [`AzothError::OutOfRange`] if `T` or `density` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn chung_dense_conductivity(
    t: ThermodynamicTemperature,
    density: f64,
    x: &[f64],
    tc: &[f64],
    critical_volume: &[f64],
    molar_mass: &[f64],
    omega: &[f64],
    ideal_gas_cv: &[f64],
    dipole: &[f64],
    association: &[f64],
) -> Result<ChungDenseConductivityResult> {
    let spec = &model_gen::CHUNG_DENSE_CONDUCTIVITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "density" => Some(density),
            _ => None,
        },
        &mut warnings,
    )?;
    let count = x.len();
    if [
        tc.len(),
        critical_volume.len(),
        molar_mass.len(),
        omega.len(),
        ideal_gas_cv.len(),
        dipole.len(),
        association.len(),
    ]
    .iter()
    .any(|&length| length != count)
    {
        return Err(AzothError::invalid_input(
            "x",
            "every component vector must have one entry per component",
        ));
    }
    if x.iter().any(|&value| value < 0.0) || (x.iter().sum::<f64>() - 1.0).abs() > 1.0e-8 {
        return Err(AzothError::invalid_input(
            "x",
            "Chung requires normalized nonempty composition",
        ));
    }

    let mut volume_roots = vec![0.0; count];
    let mut critical_temperatures = vec![0.0; count];
    let mut masses = vec![0.0; count];
    let mut dipoles_squared = vec![0.0; count];
    let mut association_roots = vec![0.0; count];
    let mut cv = 0.0;
    let mut actual_molar_mass = 0.0;
    for index in 0..count {
        let fraction = x[index];
        if fraction == 0.0 {
            continue;
        }
        if !(critical_volume[index] > 0.0 && tc[index] > 0.0 && molar_mass[index] > 0.0) {
            return Err(AzothError::invalid_input(
                "x",
                "Chung requires positive critical volume, critical temperature and molar mass",
            ));
        }
        if association[index] < 0.0 || !omega[index].is_finite() || !dipole[index].is_finite() {
            return Err(AzothError::invalid_input(
                "x",
                "Chung requires finite transport parameters and nonnegative association",
            ));
        }
        volume_roots[index] = (critical_volume[index] * 1.0e6).cbrt();
        critical_temperatures[index] = tc[index];
        masses[index] = molar_mass[index] * 1000.0;
        dipoles_squared[index] = dipole[index] * dipole[index];
        association_roots[index] = association[index].sqrt();
        cv += fraction * ideal_gas_cv[index];
        actual_molar_mass += fraction * molar_mass[index];
    }

    let mut volume = 0.0;
    let mut temperature_numerator = 0.0;
    let mut mass_numerator = 0.0;
    let mut omega_numerator = 0.0;
    let mut dipole_numerator = 0.0;
    let mut mixed_association = 0.0;
    for i in 0..count {
        if x[i] == 0.0 {
            continue;
        }
        for j in i..count {
            if x[j] == 0.0 {
                continue;
            }
            let weight = x[i] * x[j] * if i == j { 1.0 } else { 2.0 };
            let diameter_squared = volume_roots[i] * volume_roots[j];
            let pair_volume = diameter_squared * diameter_squared.sqrt();
            let pair_temperature = (critical_temperatures[i] * critical_temperatures[j]).sqrt();
            let pair_mass = 2.0 * masses[i] * masses[j] / (masses[i] + masses[j]);
            volume += weight * pair_volume;
            temperature_numerator += weight * pair_volume * pair_temperature;
            mass_numerator += weight * diameter_squared * pair_temperature * pair_mass.sqrt();
            omega_numerator += weight * pair_volume * 0.5 * (omega[i] + omega[j]);
            dipole_numerator += weight * dipoles_squared[i] * dipoles_squared[j] / pair_volume;
            mixed_association += weight * association_roots[i] * association_roots[j];
        }
    }
    if !(volume.is_finite() && volume > 0.0) {
        return Err(AzothError::invalid_input(
            "x",
            "the conformal volume is not positive",
        ));
    }
    let effective_tc = temperature_numerator / volume;
    let effective_mass_root = mass_numerator / (effective_tc * volume.powf(2.0 / 3.0));
    let effective_molar_mass = effective_mass_root * effective_mass_root / 1000.0;
    let effective_dipole = (volume * dipole_numerator).sqrt().sqrt();
    let molar_density = density / actual_molar_mass;
    let k = calculate_conductivity(
        t.value,
        molar_density,
        effective_molar_mass,
        effective_tc,
        volume,
        omega_numerator / volume,
        cv,
        effective_dipole,
        mixed_association,
    )?;
    Ok(ChungDenseConductivityResult {
        k: watts_per_meter_kelvin(k),
        warnings,
    })
}
