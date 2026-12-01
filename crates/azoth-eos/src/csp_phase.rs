//! `eos.csp_phase` - the corresponding-states SRK phase over a methane BWRS reference.
//!
//! Spec: `specs/models/eos/csp_phase.toml`. NeqSim's `PhaseCSPsrkEos` maps an SRK phase
//! onto one mole of methane in a BWRS reference by two scales,
//!
//! ```text
//! h_scale = b / bref
//! f_scale = a bref / (a_ref b)
//! T_ref   = T / f_scale(T_ref)          (the fixed point)
//! V_ref   = V / h_scale
//! ```
//!
//! and **`f_scale * F_ref * T_ref/T` is exactly `F_ref`**, so the mapped phase's residual
//! Helmholtz is the reference's at the mapped state. The derivatives are that same state
//! chained through `dT_ref/dT` and `dV_ref/dV`, which is all this kernel carries.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kelvins,
};
use azoth_core::{AzothError, Result};

use crate::bwrs::{self, R_SI};
use crate::bwrs_mixture;
use crate::cpa_phase::{check_phase_inputs, side_of};
use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::CspPhaseResult;

/// One CSP-SRK phase's state at a temperature, pressure and composition.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `x` is not one entry per component or is not a
///   composition, a name is not in the databank, an ion is named, or `compressed_phase`
///   is neither root's spelling.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive, or a scale or reference
///   state is not finite and positive.
/// * [`AzothError::SolverNotConverged`] if the reference-temperature fixed point misses
///   its tolerance in 100 iterations.
/// * [`AzothError::PropertyUnavailable`] if methane has no BWRS coefficient set.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn csp_phase(
    components: &[String],
    T: ThermodynamicTemperature,
    P: Pressure,
    x: &[f64],
    compressed_phase: &str,
) -> Result<CspPhaseResult> {
    let spec = &model_gen::CSP_PHASE_SPEC;
    check_phase_inputs(spec, T, P, x, components.len(), "x")?;

    let side = side_of(compressed_phase)?;
    let t = T.value;
    let p = P.value;
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, _) = crate::databank::mixture_of(&names, crate::Cubic::Srk, None)?;
    let reduced = mixture.reduced_parameters(T, P)?;
    let warnings = reduced.warnings.clone();
    let state = mixture.phase_state(&reduced, x, side)?;

    // Per-component molar attraction and covolume, and the attraction's first two
    // temperature derivatives. `reduced.a` is `a_i P/(R T)^2`; `psi` is
    // `Tr alpha'(Tr)/alpha`, so `a_i' = a_i psi/T` and
    // `a_i'' = a_i (psi^2 + psi_t - psi)/T^2`.
    let rt = R_SI * t;
    let a: Vec<f64> = reduced.a.iter().map(|&value| value * rt * rt / p).collect();
    let a_t: Vec<f64> = a
        .iter()
        .zip(&reduced.psi)
        .map(|(&ai, &psi)| ai * psi / t)
        .collect();
    let a_tt: Vec<f64> = a
        .iter()
        .zip(reduced.psi.iter().zip(&reduced.psi_t))
        .map(|(&ai, (&psi, &psi_t))| ai * (psi * psi + psi_t - psi) / (t * t))
        .collect();
    let b: Vec<f64> = reduced.b.iter().map(|&value| value * rt / p).collect();

    let (a_mix, a_mix_t, a_mix_tt) = mixture_attraction(x, &a, &a_t, &a_tt, &mixture);
    let b_mix: f64 = x.iter().zip(&b).map(|(&xi, &bi)| xi * bi).sum();
    positive("a_mix", a_mix)?;
    positive("b_mix", b_mix)?;

    // The reference: one mole of methane in a BWRS phase. `bref` is the class's
    // `(2^(1/3) - 1)/3 R Tc/Pc`.
    let coefficients = crate::databank::bwrs_coefficients("methane").ok_or_else(|| {
        AzothError::property_unavailable(
            "methane",
            "MBWR-32 coefficients".to_string(),
            "the CSP reference phase is one mole of methane, and the class builds it \
             unconditionally"
                .to_string(),
        )
    })?;
    let (methane_mixture, _) = crate::databank::mixture_of(&["methane"], crate::Cubic::Srk, None)?;
    let methane = &methane_mixture.components()[0];
    let bref = (2.0f64.cbrt() - 1.0) / 3.0 * R_SI * methane.tc.value / methane.pc.value;

    let reference = |t_ref: f64| -> Result<(f64, f64, f64)> {
        let reduced = methane_mixture.reduced_parameters(kelvins(t_ref), P)?;
        let a_ref = reduced.a[0] * (R_SI * t_ref).powi(2) / p;
        let psi = reduced.psi[0];
        let psi_t = reduced.psi_t[0];
        Ok((
            a_ref,
            a_ref * psi / t_ref,
            a_ref * (psi * psi + psi_t - psi) / (t_ref * t_ref),
        ))
    };

    let mut t_ref = t;
    let mut converged = false;
    let mut residual = f64::INFINITY;
    for _ in 0..100 {
        let (a_ref, _, _) = reference(t_ref)?;
        positive("reference attraction", a_ref)?;
        let f_scale = positive("energy scale", a_mix * bref / (a_ref * b_mix))?;
        let mapped = t / f_scale;
        positive("reference temperature", mapped)?;
        residual = ((mapped - t_ref) / t_ref).abs();
        if residual <= 1e-10 {
            t_ref = mapped;
            converged = true;
            break;
        }
        t_ref = 0.5 * (t_ref + mapped);
    }
    if !converged {
        return Err(AzothError::SolverNotConverged {
            iterations: 100,
            residual,
            tolerance: 1e-10,
        });
    }

    let (a_ref, a_ref_t, a_ref_tt) = reference(t_ref)?;
    let f_scale = positive("energy scale", a_mix * bref / (a_ref * b_mix))?;
    let h_scale = positive("volume scale", b_mix / bref)?;

    let v = positive("molar volume", state.z * R_SI * t / p)?;
    let v_ref = positive("reference molar volume", v / h_scale)?;
    // The BWRS coefficients are in mol/L; the reference molar volume is m3/mol.
    let rho_l = 1.0 / (1000.0 * v_ref);

    let bs = bwrs::bp(t_ref, &coefficients.a);
    let es = bwrs::be(t_ref, &coefficients.a);
    let bt = bwrs::bp_dt(t_ref, &coefficients.a);
    let et = bwrs::be_dt(t_ref, &coefficients.a);
    let btt = bwrs::bp_dt_dt(t_ref, &coefficients.a);
    let ett = bwrs::be_dt_dt(t_ref, &coefficients.a);
    let (mb, me, gamma) = bwrs_mixture::mix(&[1.0], &[bs], &[es], &[coefficients.rhoc]);

    let f_ref = bwrs::helmholtz(t_ref, rho_l, &mb, &me, gamma);
    let f_r = bwrs::d_helmholtz_drho(t_ref, rho_l, &mb, &me, gamma);
    let f_rr = bwrs::d2_helmholtz_drho2(t_ref, rho_l, &mb, &me, gamma);
    let f_t_ref = bwrs::d_helmholtz_dt(t_ref, rho_l, &mb, &me, &bt, &et, gamma);
    let f_tt_ref = bwrs::d2_helmholtz_dt2(t_ref, rho_l, &mb, &me, &bt, &et, &btt, &ett, gamma);
    let f_tr_ref = bwrs::d2_helmholtz_dtdrho(t_ref, rho_l, &mb, &me, &bt, &et, gamma);

    // The density integrals are in mol/L; the reference derivatives are with respect to
    // the molar volume in m3/mol. `rho = 1/(1000 V)` gives `drho/dV = -1000 rho^2`, so
    // the chain carries 1e6 in the second derivative.
    let f_v_ref = f_r * (-1000.0 * rho_l * rho_l);
    let f_vv_ref = f_rr * 1.0e6 * rho_l.powi(4) + 2.0 * f_r * 1.0e6 * rho_l.powi(3);
    let f_vt_ref = f_tr_ref * (-1000.0 * rho_l * rho_l);

    // The implicit reference temperature's derivatives at fixed volume and composition.
    let reference_slope = 1.0 / t_ref - a_ref_t / a_ref;
    let reference_curvature =
        -1.0 / (t_ref * t_ref) - a_ref_tt / a_ref + (a_ref_t / a_ref) * (a_ref_t / a_ref);
    let mixture_curvature =
        -1.0 / (t * t) - a_mix_tt / a_mix + (a_mix_t / a_mix) * (a_mix_t / a_mix);
    let t_ref_t = (1.0 / t - a_mix_t / a_mix) / reference_slope;
    let t_ref_tt = (mixture_curvature - reference_curvature * t_ref_t * t_ref_t) / reference_slope;

    let residual_helmholtz = f_ref;
    let f_v = f_v_ref / h_scale;
    let f_vv = f_vv_ref / (h_scale * h_scale);
    let f_t = f_t_ref * t_ref_t;
    let f_tt = f_tt_ref * t_ref_t * t_ref_t + f_t_ref * t_ref_tt;
    let f_vt = f_vt_ref * t_ref_t / h_scale;

    let z = state.z;
    let phi_rho = -v * f_v;
    let phi_rho_rho = 2.0 * v * f_v + v * v * f_vv;
    let phi_t = t * f_t;
    let phi_t_t = t * t * f_tt;
    let phi_rho_t = -v * t * f_vt;
    let denominator = 1.0 + 2.0 * phi_rho + phi_rho_rho;
    positive_finite("heat-capacity denominator", denominator)?;

    let h_res = R_SI * t * (z - 1.0 - phi_t);
    let s_res = R_SI * (z.ln() - residual_helmholtz - phi_t);
    let cv_res = -R_SI * (2.0 * phi_t + phi_t_t);
    let cp_res = cv_res + R_SI * (z + phi_rho_t).powi(2) / denominator - R_SI;

    let mut component_f_scale = Vec::with_capacity(x.len());
    let mut component_h_scale = Vec::with_capacity(x.len());
    let mut ln_phi = Vec::with_capacity(x.len());
    let psi_ref = a_ref_t / a_ref * t_ref;
    for i in 0..x.len() {
        let h_i = b[i] / bref;
        let mut row = 0.0;
        for j in 0..x.len() {
            row += x[j] * (1.0 - mixture.kij(i, j)) * (a[i] * a[j]).sqrt();
        }
        let term_l = 2.0 * row / a_mix;
        let f_i = (term_l - h_i / h_scale - psi_ref) / (1.0 - psi_ref) * f_scale;
        let ratio = 1.0 - f_i / f_scale;
        let term1 = f_i * residual_helmholtz / f_scale;
        let term2 = f_t_ref * ratio * t_ref + f_v_ref * (-h_i / h_scale * v_ref);
        // `f_scale * T_ref/T` is one, so the class's `term3` carries no `T_ref`.
        let term3 = residual_helmholtz * ratio;
        ln_phi.push(term1 + term2 + term3 - z.ln());
        component_f_scale.push(f_i);
        component_h_scale.push(h_i);
    }

    Ok(CspPhaseResult {
        z_factor: z,
        ln_phi,
        h_res: joules_per_mole(h_res),
        s_res: joules_per_mole_kelvin(s_res),
        cp_res: joules_per_mole_kelvin(cp_res),
        molar_volume: cubic_meters_per_mole(v),
        residual_helmholtz,
        f_scale,
        h_scale,
        reference_temperature: kelvins(t_ref),
        reference_pressure: azoth_core::units::pascals(p * h_scale / f_scale),
        reference_molar_volume: cubic_meters_per_mole(v_ref),
        component_f_scale,
        component_h_scale,
        warnings,
    })
}

/// The mixture attraction and its first two temperature derivatives under the classic
/// rule, `a_ij = sqrt(a_i a_j)(1 - kij)`.
fn mixture_attraction(
    x: &[f64],
    a: &[f64],
    a_t: &[f64],
    a_tt: &[f64],
    mixture: &Mixture,
) -> (f64, f64, f64) {
    let mut value = 0.0;
    let mut first = 0.0;
    let mut second = 0.0;
    for i in 0..x.len() {
        for j in 0..x.len() {
            let cross = (a[i] * a[j]).sqrt();
            if cross == 0.0 {
                continue;
            }
            let k = 1.0 - mixture.kij(i, j);
            let weight = x[i] * x[j] * k;
            value += weight * cross;
            let slope = 0.5 * (a_t[i] * a[j] + a[i] * a_t[j]) / cross;
            first += weight * slope;
            let numerator = a_t[i] * a[j] + a[i] * a_t[j];
            let curvature = 0.5 * (a_tt[i] * a[j] + 2.0 * a_t[i] * a_t[j] + a[i] * a_tt[j]) / cross
                - 0.25 * numerator * numerator / (cross * cross * cross);
            second += weight * curvature;
        }
    }
    (value, first, second)
}

fn positive(field: &str, value: f64) -> Result<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(AzothError::out_of_range(
            field,
            value,
            "a CSP scale or reference state must be finite and positive; the class refuses \
             a non-positive intermediate rather than continuing with a NaN",
        ))
    }
}

fn positive_finite(field: &str, value: f64) -> Result<f64> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(AzothError::out_of_range(
            field,
            value,
            "the mapped Helmholtz curvature must be finite and positive for the residual \
             heat capacity",
        ))
    }
}
