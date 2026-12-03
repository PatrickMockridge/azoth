//! `eos.bns_lbc_viscosity` - the BNS-fitted LBC viscosity.

use azoth_core::units::{MolarVolume, Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::lbc_viscosity::ViscosityPhase;
use crate::model_gen;
use crate::results::BnsLbcViscosityResult;

const DENSE: [f64; 5] = [0.1023, 0.023364, 0.058533, -0.0392852, 0.00926279];

/// The class's water viscosity, in micropoise.
fn water_viscosity_micropoise(temperature: f64, pressure_bar: f64) -> f64 {
    let celsius = temperature - 273.15;
    let base = 2.414e-5 * 10.0_f64.powf(247.8 / (celsius + 133.15));
    base * (0.002 * pressure_bar.max(0.0)).exp() * 1.0e7
}

/// The BNS phase viscosity: LBC's arithmetic with the BNS parameters and the BNS molar
/// density `0.1/(V - Vtrans)`.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the vectors differ in length, `x` is not a
///   composition, or the translated molar volume is not positive.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn bns_lbc_viscosity(
    t: ThermodynamicTemperature,
    p: Pressure,
    x: &[f64],
    tc: &[f64],
    pc: &[f64],
    molar_mass: &[f64],
    critical_volume: &[f64],
    molar_volume: MolarVolume,
    molar_volume_translation: MolarVolume,
    phase_type: ViscosityPhase,
) -> Result<BnsLbcViscosityResult> {
    let spec = &model_gen::BNS_LBC_VISCOSITY_SPEC;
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
    let count = x.len();
    if [tc.len(), pc.len(), molar_mass.len(), critical_volume.len()]
        .iter()
        .any(|&length| length != count)
    {
        return Err(AzothError::invalid_input(
            "x",
            "the composition, critical and molar-mass vectors must have one entry per component",
        ));
    }
    if x.iter().any(|&value| value < 0.0) || (x.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "x",
            "mole fractions must be non-negative and sum to one",
        ));
    }
    let translated_volume = molar_volume.value - molar_volume_translation.value;
    if !translated_volume.is_finite() || translated_volume <= 0.0 {
        return Err(AzothError::invalid_input(
            "molar_volume",
            "the BNS molar volume minus its translation must be positive",
        ));
    }

    let mut volume_mix = 0.0;
    let mut pseudo_tc = 0.0;
    let mut pseudo_pc_atm = 0.0;
    let mut mixture_mass = 0.0;
    let mut weighted = 0.0;
    let mut mass_sqrt_sum = 0.0;
    for index in 0..count {
        let vc_cm3 = critical_volume[index] * 1.0e6;
        if !vc_cm3.is_finite() || vc_cm3 <= 0.0 {
            return Err(AzothError::invalid_input(
                "critical_volume",
                format!("component {index} needs a finite positive critical volume"),
            ));
        }
        let mass_g = molar_mass[index] * 1000.0;
        let temperature_critical = tc[index];
        let pc_atm = pc[index] / 1.0e5 / 1.01325;
        let tr = t.value / temperature_critical;
        let temp2 = temperature_critical.powf(1.0 / 6.0) / (mass_g.sqrt() * pc_atm.powf(2.0 / 3.0));
        let low = if tr <= 1.5 {
            34.0e-5 / temp2 * tr.powf(0.94)
        } else {
            17.78e-5 / temp2 * (4.58 * tr - 1.67).powf(5.0 / 8.0)
        } * 1.0e4;
        weighted += x[index] * low * mass_g.sqrt();
        mass_sqrt_sum += x[index] * mass_g.sqrt();
        volume_mix += x[index] * vc_cm3;
        pseudo_tc += x[index] * temperature_critical;
        pseudo_pc_atm += x[index] * pc_atm;
        mixture_mass += x[index] * mass_g;
    }

    let low_viscosity = weighted
        / if mass_sqrt_sum == 0.0 {
            1.0
        } else {
            mass_sqrt_sum
        };
    let reference = if phase_type == ViscosityPhase::Aqueous {
        water_viscosity_micropoise(t.value, p.value / 1.0e5)
    } else {
        low_viscosity
    };
    let critical_density = if volume_mix > 0.0 {
        1.0 / volume_mix
    } else {
        0.0
    };
    // 0.1/(V - Vtrans) in NeqSim's 1e-5 m3/mol is 1e-6/(V - Vtrans) in SI.
    let molar_density = 1.0e-6 / translated_volume;
    let reduced_density = if critical_density > 0.0 {
        molar_density / critical_density
    } else {
        0.0
    };
    let epsilon_mix = if mixture_mass > 0.0 && pseudo_pc_atm > 0.0 {
        pseudo_tc.powf(1.0 / 6.0) / (mixture_mass.sqrt() * pseudo_pc_atm.powf(2.0 / 3.0))
    } else {
        0.0
    };
    let mut dense = 0.0;
    if phase_type != ViscosityPhase::Aqueous && epsilon_mix > 0.0 && reduced_density > 0.0 {
        let poly = DENSE[0]
            + DENSE[1] * reduced_density
            + DENSE[2] * reduced_density.powi(2)
            + DENSE[3] * reduced_density.powi(3)
            + DENSE[4] * reduced_density.powi(4);
        dense = ((poly.powi(4) - 1.0e-4) / epsilon_mix).max(0.0) * 1.0e4;
    }
    Ok(BnsLbcViscosityResult {
        mu: pascal_seconds((dense + reference) / 1.0e7),
        warnings,
    })
}
