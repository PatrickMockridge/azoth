//! `eos.lbc_viscosity` - the Lohrenz-Bray-Clark liquid viscosity.

use azoth_core::units::{MassDensity, Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::LbcViscosityResult;

/// The four phase kinds the class distinguishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViscosityPhase {
    /// A gas phase.
    Gas,
    /// An oil phase.
    Oil,
    /// An aqueous phase.
    Aqueous,
    /// A liquid phase.
    Liquid,
}

impl std::str::FromStr for ViscosityPhase {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "gas" => Ok(Self::Gas),
            "oil" => Ok(Self::Oil),
            "aqueous" => Ok(Self::Aqueous),
            "liquid" => Ok(Self::Liquid),
            other => Err(format!(
                "`{other}` is not one of gas, oil, aqueous or liquid"
            )),
        }
    }
}

const DENSE: [f64; 5] = [0.10230, 0.023364, 0.058533, -0.040758, 0.0093324];

/// The class's water viscosity, in micropoise.
fn water_viscosity_micropoise(temperature: f64, pressure_bar: f64) -> f64 {
    let celsius = temperature - 273.15;
    let base = 2.414e-5 * 10.0_f64.powf(247.8 / (celsius + 133.15));
    base * (0.002 * pressure_bar.max(0.0)).exp() * 1.0e7
}

/// The LBC liquid viscosity of a phase.
///
/// The density is the physical-properties density, which the class's molar density
/// divides by the mixture molar mass; the critical volumes are the class's effective
/// `getCriticalVolume` in cm3/mol.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition, or a component carries no
///   molar mass or critical volume.
/// * [`AzothError::OutOfRange`] if `T`, `P` or `density` is not positive.
#[allow(clippy::too_many_arguments)] // The signature is the spec's declared inputs.
pub fn lbc_viscosity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    density: MassDensity,
    z: &[f64],
    critical_volume: &[f64],
    phase_type: ViscosityPhase,
) -> Result<LbcViscosityResult> {
    let spec = &model_gen::LBC_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "density" => Some(density.value),
            _ => None,
        },
        &mut warnings,
    )?;
    let components = mixture.components();
    if z.len() != components.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a mixture of {} components needs {} mole fractions, got {}",
                components.len(),
                components.len(),
                z.len()
            ),
        ));
    }
    if z.iter().any(|&value| value < 0.0) || (z.iter().sum::<f64>() - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            "mole fractions must be non-negative and sum to one",
        ));
    }
    if critical_volume.len() != components.len() {
        return Err(AzothError::invalid_input(
            "critical_volume",
            format!(
                "a mixture of {} components needs {} critical volumes, got {}",
                components.len(),
                components.len(),
                critical_volume.len()
            ),
        ));
    }

    let mut volume_mix = 0.0;
    let mut pseudo_tc = 0.0;
    let mut pseudo_pc_atm = 0.0;
    let mut mixture_mass = 0.0;
    let mut weighted = 0.0;
    let mut mass_sqrt_sum = 0.0;
    for (index, (component, &xi)) in components.iter().zip(z).enumerate() {
        let vc_cm3 = critical_volume[index] * 1.0e6;
        if !vc_cm3.is_finite() || vc_cm3 <= 0.0 {
            return Err(AzothError::invalid_input(
                "critical_volume",
                format!(
                    "component {index} needs a finite positive critical volume, got {}",
                    critical_volume[index]
                ),
            ));
        }
        let mass_g = component.molar_mass.ok_or_else(|| {
            AzothError::invalid_input("components", "a component carries no molar mass")
        })? * 1000.0;
        let tc = component.tc.value;
        let pc_atm = component.pc.value / 1.0e5 / 1.01325;
        let tr = t.value / tc;
        let temp2 = tc.powf(1.0 / 6.0) / (mass_g.sqrt() * pc_atm.powf(2.0 / 3.0));
        let low = if tr < 1.5 {
            34.0e-5 / temp2 * tr.powf(0.94)
        } else {
            17.78e-5 / temp2 * (4.58 * tr - 1.67).powf(5.0 / 8.0)
        } * 1.0e4; // cP -> micropoise
        weighted += xi * low * mass_g.sqrt();
        mass_sqrt_sum += xi * mass_g.sqrt();
        volume_mix += xi * vc_cm3;
        pseudo_tc += xi * tc;
        pseudo_pc_atm += xi * pc_atm;
        mixture_mass += xi * mass_g;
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
    let molar_density = density.value / (mixture_mass / 1000.0) / 1.0e6; // mol/cm3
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
    Ok(LbcViscosityResult {
        mu: pascal_seconds((dense + reference) / 1.0e7),
        warnings,
    })
}
