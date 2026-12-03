//! `eos.pfct_mod86_viscosity` - the Pedersen 1986 (PFCT Mod86) liquid viscosity.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::PfctMod86ViscosityResult;
use crate::viscosity::{METHANE_M, METHANE_PC, METHANE_TC, methane_srk_density};

const GVCOEF: [f64; 9] = [
    -2.090_975e5,
    2.647_269e5,
    -1.472_818e5,
    4.716_740e4,
    -9.491_872e3,
    1.219_979e3,
    -9.627_993e1,
    4.274_152,
    -8.141_531e-2,
];
const VIS_REF_A: f64 = 1.696_985_927;
const VIS_REF_B: f64 = -0.133_372_346;
const VIS_REF_C: f64 = 1.4;
const VIS_REF_F: f64 = 168.0;
const VISC_REF_J: [f64; 7] = [
    -1.035_060_586e1,
    1.757_159_967_1e1,
    -3.019_391_865_6e3,
    1.887_301_159_4e2,
    4.290_360_948_8e-2,
    1.452_902_344_4e2,
    6.127_681_870_6e3,
];
const VISC_REF_K: [f64; 7] = [
    -9.746_02, 18.083_4, -4_126.66, 44.605_5, 0.976_544, 81.813_4, 15_649.9,
];
/// The Mod86 reference critical density in kg/L, the class's `162.66e-3`.
const CRIT_REF_DENSITY: f64 = 0.162_66;

/// The class's `getRefComponentViscosity`, Mod86's reference correlation.
fn get_ref_component_viscosity(t0: f64, p0_pa: f64) -> Result<f64> {
    let rho = methane_srk_density(t0, p0_pa)?;
    let mol_dens = rho * 1.0e-3; // kg/L = g/cm3
    let red_mol_dens = (mol_dens - CRIT_REF_DENSITY) / CRIT_REF_DENSITY;

    let visc_ref_o = GVCOEF[0] * t0.powi(-1)
        + GVCOEF[1] * t0.powf(-2.0 / 3.0)
        + GVCOEF[2] * t0.powf(-1.0 / 3.0)
        + GVCOEF[3]
        + GVCOEF[4] * t0.powf(1.0 / 3.0)
        + GVCOEF[5] * t0.powf(2.0 / 3.0)
        + GVCOEF[6] * t0
        + GVCOEF[7] * t0.powf(4.0 / 3.0)
        + GVCOEF[8] * t0.powf(5.0 / 3.0);
    let visc_ref_1 =
        (VIS_REF_A + VIS_REF_B * (VIS_REF_C - (t0 / VIS_REF_F).ln()).powi(2)) * mol_dens;

    let temp_1 = mol_dens.powf(0.1) * (VISC_REF_J[1] + VISC_REF_J[2] / t0.powf(1.5));
    let temp_2 = red_mol_dens
        * mol_dens.powf(0.5)
        * (VISC_REF_J[4] + VISC_REF_J[5] / t0 + VISC_REF_J[6] / t0.powi(2));
    let temp_3 = (temp_1 + temp_2).exp();
    let visc_ref_2 = (VISC_REF_J[0] + VISC_REF_J[3] / t0).exp() * (temp_3 - 1.0);

    let temp_4 = mol_dens.powf(0.1) * (VISC_REF_K[1] + VISC_REF_K[2] / t0.powf(1.5));
    let temp_5 = red_mol_dens
        * mol_dens.powf(0.5)
        * (VISC_REF_K[4] + VISC_REF_K[5] / t0 + VISC_REF_K[6] / t0.powi(2));
    let temp_6 = (temp_4 + temp_5).exp();
    // visRefE is 1.0 and visRefG is 0.0, the class's own constants.
    let visc_ref_3 = 0.0 * (VISC_REF_K[0] + VISC_REF_K[3] / t0).exp() * (temp_6 - 1.0);

    Ok((visc_ref_o + visc_ref_1 + visc_ref_2 + visc_ref_3) / 1.0e7)
}

/// The PFCT Mod86 liquid viscosity of a mixture.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition or `csp_factors` is not
///   four finite values.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive.
pub fn pfct_mod86_viscosity(
    mixture: &Mixture,
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    csp_factors: &[f64],
) -> Result<PfctMod86ViscosityResult> {
    let spec = &model_gen::PFCT_MOD86_VISCOSITY_SPEC;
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
    if csp_factors.len() != 4 || csp_factors.iter().any(|value| !value.is_finite()) {
        return Err(AzothError::invalid_input(
            "csp_factors",
            "the CSP correction needs exactly four finite factors",
        ));
    }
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

    let n = components.len();
    let mut temp_tc1 = 0.0;
    let mut temp_tc2 = 0.0;
    let mut mw_temp = 0.0;
    let mut mm_temp = 0.0;
    for i in 0..n {
        let mass_i = components[i].molar_mass.ok_or_else(|| {
            AzothError::invalid_input("components", "a component carries no molar mass")
        })?;
        let tc_i = components[i].tc.value;
        let pc_i = components[i].pc.value / 1.0e5;
        for j in 0..n {
            let tc_j = components[j].tc.value;
            let pc_j = components[j].pc.value / 1.0e5;
            let temp_var = z[i]
                * z[j]
                * ((tc_i / pc_i).powf(1.0 / 3.0) + (tc_j / pc_j).powf(1.0 / 3.0)).powi(3);
            temp_tc1 += temp_var * (tc_i * tc_j).sqrt();
            temp_tc2 += temp_var;
        }
        mw_temp += z[i] * mass_i.powi(2);
        mm_temp += z[i] * mass_i;
    }
    if temp_tc2 < 1.0e-10 {
        return Ok(PfctMod86ViscosityResult {
            mu: pascal_seconds(0.0),
            warnings,
        });
    }
    let pc_mix = 8.0 * temp_tc1 / (temp_tc2 * temp_tc2);
    let tc_mix = temp_tc1 / temp_tc2;
    let m_mix =
        (mm_temp + 1.304e-4 * ((mw_temp / mm_temp).powf(2.303) - mm_temp.powf(2.303))) * 1.0e3; // g/mol

    let pressure_bar = p.value / 1.0e5;
    let tc0 = METHANE_TC;
    let pc0_bar = METHANE_PC / 1.0e5;
    let t_scaled = t.value * tc0 / tc_mix;
    let p_scaled_bar = pressure_bar * pc0_bar / pc_mix;
    let rho_scaled = methane_srk_density(t_scaled, p_scaled_bar * 1.0e5)?;
    let mol_dens = rho_scaled / METHANE_M * 1.0e-3; // mol/dm3
    let red_dens = mol_dens / 10.15;
    let alfa_mix = 1.0 + 7.378e-3 * red_dens.powf(1.847) * m_mix.powf(0.5173);
    let alfa0 = 1.0 + 7.378e-3 * red_dens.powf(1.847) * (METHANE_M * 1.0e3).powf(0.5173);
    let t0 = t.value * tc0 / tc_mix * alfa0 / alfa_mix;
    let p0_bar = pressure_bar * pc0_bar / pc_mix * alfa0 / alfa_mix;
    let reference = get_ref_component_viscosity(t0, p0_bar * 1.0e5)?;
    let mu = reference
        * (tc_mix / tc0).powf(-1.0 / 6.0 * csp_factors[0])
        * (pc_mix / pc0_bar).powf(2.0 / 3.0 * csp_factors[1])
        * (m_mix / (METHANE_M * 1.0e3)).powf(0.5 * csp_factors[2])
        * (alfa_mix / alfa0).powf(csp_factors[3]);
    Ok(PfctMod86ViscosityResult {
        mu: pascal_seconds(mu),
        warnings,
    })
}
