//! `eos.bns_phase` - the Burgoyne-Nielsen-Stanko phase state.
//!
//! Spec: `specs/models/eos/bns_phase.toml`. NeqSim's `PhaseBNS` is Peng-Robinson with
//! per-component `omega_a`/`omega_b`, a fixed ten-pair temperature-dependent BIP table
//! (`kij = k0 + slope*Tc_pair/T`, NeqSim's `ClassicSRKT` type 1), and a volume
//! translation `c_i = vshift_i*b_i`. The component order is the class's:
//! CO2, H2S, N2, H2, HC, He.

use azoth_core::Result;
use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, kelvins, pascals,
};

use crate::association::R;
use crate::cpa_phase::{check_phase_inputs, phase_state_of_reduced, side_of};
use crate::mixing_rule::MixingRule;
use crate::mixture::{Component, Mixture};
use crate::model_gen;
use crate::results::BnsPhaseResult;

const HYDROCARBON_INDEX: usize = 4;
const HELIUM_INDEX: usize = 5;

const PAIRS: [(usize, usize); 10] = [
    (4, 0),
    (4, 1),
    (4, 2),
    (4, 3),
    (0, 1),
    (0, 2),
    (0, 3),
    (1, 2),
    (1, 3),
    (2, 3),
];
const CONSTS: [f64; 10] = [
    -0.145561, 0.16852, -0.108, -0.0620119, 0.248638, -0.25, -0.247153, -0.204414, 0.0, -0.166253,
];
const SLOPES: [f64; 10] = [
    0.276572, -0.122378, 0.0605506, 0.0427873, -0.138185, 0.11602, 0.16377, 0.234417, 0.0,
    0.0788129,
];

fn deg_r_to_k(deg_r: f64) -> f64 {
    deg_r * 5.0 / 9.0
}

/// The class's fixed ten-pair `k0` matrix and its `T1 = slope * Tc_pair` matrix, in
/// row-major order. The HC pairs use the HC slot's own critical temperature, as
/// `PhaseBNS` reads `getComponent(4).getTC()`; the others are the class's fixed Rankine
/// values. A helium slot is zero against every other component.
fn bip_table(tc: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = tc.len();
    let mut kij = vec![0.0; n * n];
    let mut kij_t = vec![0.0; n * n];
    if n > HYDROCARBON_INDEX {
        let hc_tc = tc[HYDROCARBON_INDEX];
        let tcs_pair = [
            hc_tc,
            hc_tc,
            hc_tc,
            hc_tc,
            deg_r_to_k(547.416),
            deg_r_to_k(547.416),
            deg_r_to_k(547.416),
            deg_r_to_k(672.12),
            deg_r_to_k(672.12),
            deg_r_to_k(227.16),
        ];
        for k in 0..PAIRS.len() {
            let (i, j) = PAIRS[k];
            if i >= n || j >= n {
                continue;
            }
            kij[i * n + j] = CONSTS[k];
            kij[j * n + i] = CONSTS[k];
            let t1 = SLOPES[k] * tcs_pair[k];
            kij_t[i * n + j] = t1;
            kij_t[j * n + i] = t1;
        }
    }
    if n > HELIUM_INDEX {
        for i in 0..HELIUM_INDEX {
            kij[i * n + HELIUM_INDEX] = 0.0;
            kij[HELIUM_INDEX * n + i] = 0.0;
            kij_t[i * n + HELIUM_INDEX] = 0.0;
            kij_t[HELIUM_INDEX * n + i] = 0.0;
        }
    }
    (kij, kij_t)
}

/// One BNS phase's state at a temperature, pressure and composition.
///
/// The six vectors are in the class's fixed order; the composition `x` is the mole
/// fractions over the same slots. `mixing_rule` is fixed at `CLASSIC_T2` and the
/// volume correction at `true`, as `SystemBnsEos` sets them.
///
/// # Errors
/// * [`azoth_core::AzothError::InvalidInput`] if the vectors differ in length, `x` is not
///   a composition, or `compressed_phase` is neither root's spelling.
/// * [`azoth_core::AzothError::OutOfRange`] if `T` or `P` is not positive, or no volume
///   root exists above the mixture's covolume.
#[allow(non_snake_case, clippy::too_many_arguments)] // `T`/`P` and the class's six arrays
pub fn bns_phase(
    tc: &[f64],
    pc: &[f64],
    acentric_factor: &[f64],
    omega_a: &[f64],
    omega_b: &[f64],
    volume_shift: &[f64],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<BnsPhaseResult> {
    let spec = &model_gen::BNS_PHASE_SPEC;
    let n = tc.len();
    for (name, values) in [
        ("pc", pc),
        ("acentric_factor", acentric_factor),
        ("omega_a", omega_a),
        ("omega_b", omega_b),
        ("volume_shift", volume_shift),
    ] {
        if values.len() != n {
            return Err(azoth_core::AzothError::invalid_input(
                name,
                format!("`{name}` has {} entries but `tc` has {n}", values.len()),
            ));
        }
    }
    check_phase_inputs(spec, T, P, x, n, "x")?;

    let side = side_of(compressed_phase)?;
    let mut components = Vec::with_capacity(n);
    for i in 0..n {
        components.push(Component::new(
            kelvins(tc[i]),
            pascals(pc[i]),
            acentric_factor[i],
        )?);
    }

    let (kij, kij_t) = bip_table(tc);

    let mixture = Mixture::new(components, kij.clone())?.with_mixing_rule(MixingRule::ClassicT2 {
        kij,
        kij_t,
        inverse_temperature: vec![true; n * n],
    });
    let mut reduced = mixture.reduced_parameters(T, P)?;
    let pr = crate::Cubic::Pr;
    for i in 0..n {
        reduced.a[i] *= omega_a[i] / pr.omega_a();
        reduced.b[i] *= omega_b[i] / pr.omega_b();
    }
    let state = phase_state_of_reduced(&mixture, &reduced, T, P, x, side)?;

    let mut ln_phi = state.ln_phi;
    let mut translation = 0.0;
    for i in 0..n {
        // c_i = vshift_i * b_i, and P c_i/(R T) = vshift_i * B_i.
        ln_phi[i] -= volume_shift[i] * reduced.b[i];
        translation += x[i] * volume_shift[i] * reduced.b[i] * R * T.value / P.value;
    }

    Ok(BnsPhaseResult {
        z_factor: state.z_factor,
        ln_phi,
        molar_volume: cubic_meters_per_mole(state.molar_volume),
        translation: cubic_meters_per_mole(translation),
        warnings: state.warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_k0_plus_slope_times_pair_tc() {
        let tc = [304.12, 373.4, 126.2, 26.35, 203.35003149813934];
        let (kij, kij_t) = bip_table(&tc);
        let n = tc.len();

        // Pair (0, 1), the class's fixed 547.416 R pair.
        let t1 = SLOPES[4] * deg_r_to_k(547.416);
        assert!((kij[0 * n + 1] - CONSTS[4]).abs() < 1.0e-15);
        assert!((kij_t[0 * n + 1] - t1).abs() < 1.0e-12);
        assert!(
            (kij[0 * n + 1] + kij_t[0 * n + 1] / 300.0 - (CONSTS[4] + t1 / 300.0)).abs() < 1.0e-12
        );

        // Pair (0, 4), the HC pair that reads the HC slot's own Tc.
        let t1 = SLOPES[0] * tc[HYDROCARBON_INDEX];
        assert!((kij[0 * n + 4] - CONSTS[0]).abs() < 1.0e-15);
        assert!((kij_t[0 * n + 4] - t1).abs() < 1.0e-12);
        assert_eq!(kij[4 * n + 0], kij[0 * n + 4]);
        assert_eq!(kij_t[4 * n + 0], kij_t[0 * n + 4]);
    }
}
