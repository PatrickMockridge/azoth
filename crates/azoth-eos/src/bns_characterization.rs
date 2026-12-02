//! `eos.bns_characterization` - `SystemBnsEos`'s pseudo-critical and heat-capacity
//! characterisation.
//!
//! Spec: `specs/models/eos/bns_characterization.toml`. The fixed six-slot order is
//! CO2, H2S, N2, H2, hydrocarbon, helium; the helium row is `PhaseBNS.addComponent`'s
//! fixed set. **The hydrocarbon's acentric factor, Omega pair and volume shift are not
//! updated** - the class leaves them at the constructor's values.

use azoth_core::units::{kelvins, kilograms_per_mole, pascals};
use azoth_core::{AzothError, Result, Warning, apply_checks};

use crate::model_gen;
use crate::results::BnsCharacterizationResult;

const R: f64 = 8.3144621;
const MW_AIR: f64 = 28.97;
const MW_CH4: f64 = 16.0425;
const HELIUM_MOLAR_MASS: f64 = 4.003;

const TC_CH4: f64 = 343.008 * 5.0 / 9.0;
const PC_CH4_BAR: f64 = 667.029 * 0.06894757293168;

/// The class's fixed six-slot arrays; the hydrocarbon and helium rows are replaced.
const TCS: [f64; 5] = [
    547.416 * 5.0 / 9.0,
    672.120 * 5.0 / 9.0,
    227.160 * 5.0 / 9.0,
    47.430 * 5.0 / 9.0,
    1.0,
];
const PCS_BAR: [f64; 5] = [
    1069.51 * 0.06894757293168,
    1299.97 * 0.06894757293168,
    492.84 * 0.06894757293168,
    187.53 * 0.06894757293168,
    1.0,
];
const MWS: [f64; 5] = [
    44.01 / 1000.0,
    34.082 / 1000.0,
    28.014 / 1000.0,
    2.016 / 1000.0,
    0.0,
];
const ACFS: [f64; 5] = [0.12253, 0.04909, 0.037, -0.217, -0.03899];
const OMEGA_A: [f64; 5] = [0.427671, 0.436725, 0.457236, 0.457236, 0.457236];
const OMEGA_B: [f64; 5] = [0.0696397, 0.0724345, 0.0777961, 0.0777961, 0.0777961];
const VSHIFT: [f64; 5] = [-0.27607, -0.22901, -0.21066, -0.36270, -0.19076];

/// The helium row `PhaseBNS.addComponent` installs.
const HELIUM_TC: f64 = 6.35 * 5.0 / 9.0;
const HELIUM_PC_BAR: f64 = 32.9236 * 0.06894757293168;
const HELIUM_ACF: f64 = -0.17984;
const HELIUM_OMEGA_A: f64 = 0.457236;
const HELIUM_OMEGA_B: f64 = 0.0777961;
const HELIUM_VSHIFT: f64 = -0.078082;

/// The base ideal-gas heat-capacity table, already multiplied by `R` at the end.
const CP_BASE: [[f64; 5]; 6] = [
    [
        2.725473196,
        0.004103751,
        1.5602e-5,
        -4.19321e-8,
        3.10542e-11,
    ],
    [
        4.446031265,
        -0.005296052,
        2.0533e-5,
        -2.58993e-8,
        1.25555e-11,
    ],
    [
        3.423811591,
        0.001007461,
        -4.58491e-6,
        8.4252e-9,
        -4.38083e-12,
    ],
    [
        1.421468418,
        0.018192108,
        -6.04285e-5,
        9.08033e-8,
        -5.18972e-11,
    ],
    [
        5.369051342,
        -0.014851371,
        4.86358e-5,
        -3.70187e-8,
        1.80641e-12,
    ],
    [2.5, 0.0, 0.0, 0.0, 0.0],
];
const CP_A0: [f64; 5] = [7.8570e-4, 1.3123e-3, 9.8133e-4, 1.6463e-3, 1.7306e-2];
const CP_A1: [f64; 5] = [-8.1649e-3, 5.5485e-3, 8.3258e-2, 2.0635e-1, 2.5551];

/// The hydrocarbon specific gravity with the non-hydrocarbon mass removed.
fn hydrocarbon_sg(z: &[f64; 5], helium: f64, sg: f64) -> f64 {
    let frac_hc = z[4];
    if frac_hc <= 0.0 {
        return 0.75;
    }
    let mut non_hc = helium * HELIUM_MOLAR_MASS;
    for i in 0..4 {
        non_hc += z[i] * MWS[i] * 1000.0;
    }
    (MW_CH4 / MW_AIR).max((sg - non_hc / MW_AIR) / frac_hc)
}

/// The hydrocarbon pseudo-critical pair, in K and bar.
fn pseudo_critical(sg_hc: f64, associated: bool) -> (f64, f64) {
    let x = (MW_AIR * sg_hc - MW_CH4).max(0.0);
    let (tpc, slope) = if associated {
        (
            (2695.14765 * x / (274.341701 + x) + 343.008) * 5.0 / 9.0,
            0.177497835 * 0.0283168466 / 453.59237,
        )
    } else {
        (
            (1098.10948 * x / (101.529237 + x) + 343.008) * 5.0 / 9.0,
            0.170931432 * 0.0283168466 / 453.59237,
        )
    };
    let vc_on_zc = slope * x + R * TC_CH4 / (PC_CH4_BAR * 1.0e5);
    (tpc, R * tpc / vc_on_zc / 1.0e5)
}

/// The class's heat-capacity coefficients, six slots, J/(mol K) and its derivatives.
fn heat_capacity(mws: &[f64; 6]) -> [[f64; 5]; 6] {
    let mut cp = CP_BASE.map(|row| row.map(|value| value * R));
    let x = mws[4] * 1000.0 - MW_CH4;
    for k in 0..5 {
        let scale = CP_A0[k] * x * x + CP_A1[k] * x + 1.0;
        cp[4][k] *= scale;
    }
    cp
}

/// One `SystemBnsEos` characterisation at a composition and relative density.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if a fraction is negative or the fractions sum above
///   one, or `associated_gas` is neither spelling.
/// * [`AzothError::OutOfRange`] if `sg` is not positive.
pub fn bns_characterization(
    sg: f64,
    y_co2: f64,
    y_h2s: f64,
    y_n2: f64,
    y_h2: f64,
    y_he: f64,
    associated_gas: &str,
) -> Result<BnsCharacterizationResult> {
    let spec = &model_gen::BNS_CHARACTERIZATION_SPEC;
    let mut warnings: Vec<Warning> = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "sg" => Some(sg),
            "y_co2" => Some(y_co2),
            "y_h2s" => Some(y_h2s),
            "y_n2" => Some(y_n2),
            "y_h2" => Some(y_h2),
            "y_he" => Some(y_he),
            _ => None,
        },
        &mut warnings,
    )?;

    let associated = match associated_gas {
        "associated_gas" => true,
        "gas_condensate" => false,
        other => {
            return Err(AzothError::invalid_input(
                "associated_gas",
                format!(
                    "{other:?} is not a branch this model has; it is \
                     \"associated_gas\" or \"gas_condensate\""
                ),
            ));
        }
    };
    let sum = y_co2 + y_h2s + y_n2 + y_h2 + y_he;
    if sum.is_nan() || sum > 1.0 {
        return Err(AzothError::invalid_input(
            "y_co2",
            format!("the supplied mole fractions sum to {sum}, above one"),
        ));
    }

    let z = [y_co2, y_h2s, y_n2, y_h2, 1.0 - sum];
    let helium = y_he;
    let component_count = if helium > 0.0 { 6 } else { 5 };
    let sg_hc = hydrocarbon_sg(&z, helium, sg);
    let (tc_hc, pc_hc_bar) = pseudo_critical(sg_hc, associated);

    let mut tcs = [0.0; 6];
    tcs[..5].copy_from_slice(&TCS);
    tcs[4] = tc_hc;
    tcs[5] = HELIUM_TC;
    let mut pcs = [0.0; 6];
    pcs[..5].copy_from_slice(&PCS_BAR);
    pcs[4] = pc_hc_bar;
    pcs[5] = HELIUM_PC_BAR;
    let mut mws = [0.0; 6];
    mws[..5].copy_from_slice(&MWS);
    mws[4] = sg_hc * MW_AIR / 1000.0;
    mws[5] = HELIUM_MOLAR_MASS / 1000.0;
    let acfs = [ACFS[0], ACFS[1], ACFS[2], ACFS[3], ACFS[4], HELIUM_ACF];
    let omega_a = [
        OMEGA_A[0],
        OMEGA_A[1],
        OMEGA_A[2],
        OMEGA_A[3],
        OMEGA_A[4],
        HELIUM_OMEGA_A,
    ];
    let omega_b = [
        OMEGA_B[0],
        OMEGA_B[1],
        OMEGA_B[2],
        OMEGA_B[3],
        OMEGA_B[4],
        HELIUM_OMEGA_B,
    ];
    let vshift = [
        VSHIFT[0],
        VSHIFT[1],
        VSHIFT[2],
        VSHIFT[3],
        VSHIFT[4],
        HELIUM_VSHIFT,
    ];
    let cp = heat_capacity(&mws);

    Ok(BnsCharacterizationResult {
        component_count,
        x: vec![z[0], z[1], z[2], z[3], z[4], helium],
        tc: tcs.iter().map(|value| kelvins(*value)).collect(),
        pc: pcs.iter().map(|value| pascals(*value * 1.0e5)).collect(),
        molar_mass: mws.iter().map(|value| kilograms_per_mole(*value)).collect(),
        acentric_factor: acfs.to_vec(),
        omega_a: omega_a.to_vec(),
        omega_b: omega_b.to_vec(),
        volume_shift: vshift.to_vec(),
        cp_a: cp.iter().map(|row| row[0]).collect(),
        cp_b: cp.iter().map(|row| row[1]).collect(),
        cp_c: cp.iter().map(|row| row[2]).collect(),
        cp_d: cp.iter().map(|row| row[3]).collect(),
        cp_e: cp.iter().map(|row| row[4]).collect(),
        hydrocarbon_sg: sg_hc,
        warnings,
    })
}
