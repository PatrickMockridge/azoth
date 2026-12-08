//! The Leachman reference equation of state for hydrogen.
//!
//! A multiparameter Helmholtz formulation in the reduced variables `tau = Tc/T` and
//! `delta = rho/rho_c`, with a Planck-Einstein ideal-gas part and a residual of
//! polynomial, exponential and Gaussian terms, as NeqSim's `thermo.util.leachman.Leachman`
//! carries it for the three hydrogen spin-isomers (normal, para, ortho). Every property
//! follows from the Helmholtz derivatives, so this module derives them in one place.
//!
//! Works in SI - density in mol/m³, pressure in Pa - with the equation's own
//! `R = 8.31451` J/(mol.K), the same rounded value Span-Wagner and Vega use.

// The coefficient tables are fitted data; one of them (0.6366) happens to sit near 2/pi.
#![allow(clippy::approx_constant)]

use std::cell::Cell;

/// The gas constant, J/(mol.K).
pub const R: f64 = 8.31451;
/// The molar mass of hydrogen in the equation, kg/mol.
pub const MOLAR_MASS: f64 = 0.002_015_88;
/// The molar mass in the equation's own gram units, g/mol.
pub const MOLAR_MASS_G: f64 = 2.015_88;
/// The databank molar mass the phase's `molarVolume` uses, kg/mol.
pub const COMPONENT_MOLAR_MASS: f64 = 0.002_016;
/// NeqSim's phase gas constant, J/(mol.K).
pub const NEQSIM_R: f64 = 8.314_462_1;

/// The densest reduced density the dense-root solve will consider.
///
/// A guard rather than a physical bound: the residual's exponential and Gaussian terms are
/// fitted to the fluid to about `delta = 3`, and the solve expands its bracket from the dense
/// side, so without a ceiling a state with no dense root would walk into a region where the
/// equation's own terms overflow instead of into an answer. The densest state this is reached
/// at is `delta = 2.46` - para-hydrogen at 14.4 K and 18.8 bar - so four leaves room.
const MAXIMUM_REDUCED_DENSITY: f64 = 4.0;

/// The dilute end of the same search, as a reduced density.
const MINIMUM_REDUCED_DENSITY: f64 = 1.0e-3;

/// The bracket expansion, in log density. Ten per cent a step, as the solid volume solve
/// uses.
const DENSITY_EXPANSION: f64 = 0.095_310_2;

/// How many steps the bracket may take, and how many bisections after it.
const MAXIMUM_BRACKET_STEPS: usize = 200;
const MAXIMUM_BISECTION_STEPS: usize = 200;

/// Which root of the isotherm a density solve lands on.
///
/// A pure fluid's isotherm crosses a pressure up to three times below the critical
/// temperature: a dilute root, the mechanically unstable middle one, and a dense root. Above
/// it there is one, and both selections find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DensityRoot {
    /// The dilute root, by Newton from the ideal-gas guess.
    Gas,
    /// The dense root, by bracketing from the dense side downward.
    Liquid,
}

/// The pressure a state carries at a molar density, minus the one asked for.
fn pressure_residual(t: f64, rho: f64, p: f64, ht: HydrogenType) -> f64 {
    let delta = rho / ht.rhoc();
    let res = residual(delta, ht.tc() / t, ht);
    rho * R * t * (1.0 + delta * res.alpha_delta) - p
}

/// The hydrogen spin-isomer the equation is parameterised for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HydrogenType {
    /// Normal hydrogen (the 3:1 ortho:para equilibrium mixture).
    Normal,
    /// Para-hydrogen.
    Para,
    /// Ortho-hydrogen.
    Ortho,
}

impl std::str::FromStr for HydrogenType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "normal" => Ok(HydrogenType::Normal),
            "para" => Ok(HydrogenType::Para),
            "ortho" => Ok(HydrogenType::Ortho),
            other => Err(format!(
                "unknown hydrogen type `{other}`; expected `normal`, `para` or `ortho`"
            )),
        }
    }
}

impl HydrogenType {
    /// The critical temperature, K.
    #[must_use]
    pub const fn tc(self) -> f64 {
        match self {
            HydrogenType::Normal => 33.145,
            HydrogenType::Para => 32.938,
            HydrogenType::Ortho => 33.22,
        }
    }

    /// The critical molar density, mol/m³.
    #[must_use]
    pub const fn rhoc(self) -> f64 {
        match self {
            HydrogenType::Normal => 15_508.0,
            HydrogenType::Para => 15_538.0,
            HydrogenType::Ortho => 15_445.0,
        }
    }
}

// Ideal-part parameters: `alpha^0 = ln(delta) + 1.5 ln(tau) + a0[0] + a0[1] tau +
// sum_k a0[k] ln(1 - exp(b0[k] tau))`, the Planck-Einstein ideal gas.
const NORMAL_A0: [f64; 7] = [
    -1.457_985_647_5,
    1.888_076_782,
    1.616,
    -0.4117,
    -0.792,
    0.758,
    1.217,
];
const NORMAL_B0: [f64; 7] = [
    0.0,
    0.0,
    -16.020_515_914_9,
    -22.658_017_800_6,
    -60.009_051_138_9,
    -74.943_430_381_7,
    -206.939_206_516_8,
];
const PARA_A0: [f64; 9] = [
    -1.448_589_113_4,
    1.884_521_239,
    4.302_56,
    13.0289,
    -47.7365,
    50.0013,
    -18.6261,
    0.993_973,
    0.536_078,
];
const PARA_B0: [f64; 9] = [
    0.0,
    0.0,
    -15.149_675_147_2,
    -25.092_598_214_8,
    -29.473_556_378_7,
    -35.405_914_141_7,
    -40.724_998_482,
    -163.792_579_998_8,
    -309.217_317_384_2,
];
const ORTHO_A0: [f64; 6] = [
    -1.467_544_233_6,
    1.884_506_886_2,
    2.541_51,
    -2.3661,
    1.003_65,
    1.224_47,
];
const ORTHO_B0: [f64; 6] = [
    0.0,
    0.0,
    -25.767_609_873_6,
    -43.467_790_487_7,
    -66.044_551_475_0,
    -209.753_160_746_5,
];

// Residual term counts: 7 polynomial, 2 exponential, 5 Gaussian.
const N_POLY: usize = 7;
const N_EXP: usize = 2;
const N_GAUSS: usize = 5;
const N_TOTAL: usize = N_POLY + N_EXP + N_GAUSS; // 14

const NORMAL_N: [f64; N_TOTAL] = [
    -6.93643, 0.01, 2.1101, 4.52059, 0.732564, -1.34086, 0.130985, -0.777414, 0.351944, -0.0211716,
    0.0226312, 0.032187, -0.0231752, 0.0557346,
];
const NORMAL_T: [f64; N_TOTAL] = [
    0.6844, 1.0, 0.989, 0.489, 0.803, 1.1444, 1.409, 1.754, 1.311, 4.187, 5.646, 0.791, 7.249,
    2.986,
];
const NORMAL_D: [f64; N_TOTAL] = [
    1.0, 4.0, 1.0, 1.0, 2.0, 2.0, 3.0, 1.0, 3.0, 2.0, 1.0, 3.0, 1.0, 1.0,
];
const NORMAL_PHI: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.685, -0.489, -0.103, -2.506, -1.607,
];
const NORMAL_BETA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.171, -0.2245, -0.1304, -0.2785, -0.3967,
];
const NORMAL_GAMMA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.7164, 1.3444, 1.4517, 0.7204, 1.5445,
];
const NORMAL_EPS: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.506, 0.156, 1.736, 0.67, 1.662,
];

const PARA_N: [f64; N_TOTAL] = [
    -7.33375, 0.01, 2.60375, 4.66279, 0.68239, -1.47078, 0.135801, -1.05327, 0.328239, -0.057783,
    0.044974, 0.070346, -0.040176, 0.11951,
];
const PARA_T: [f64; N_TOTAL] = [
    0.6855, 1.0, 1.0, 0.489, 0.774, 1.133, 1.386, 1.619, 1.162, 3.96, 5.276, 0.99, 6.791, 3.19,
];
const PARA_D: [f64; N_TOTAL] = [
    1.0, 4.0, 1.0, 1.0, 2.0, 2.0, 3.0, 1.0, 3.0, 2.0, 1.0, 3.0, 1.0, 1.0,
];
const PARA_PHI: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.7437, -0.5516, -0.0634, -2.1341, -1.777,
];
const PARA_BETA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.194, -0.2019, -0.0301, -0.2383, -0.3253,
];
const PARA_GAMMA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8048, 1.5248, 0.6648, 0.6832, 1.493,
];
const PARA_EPS: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5487, 0.1785, 1.28, 0.6319, 1.7104,
];

const ORTHO_N: [f64; N_TOTAL] = [
    -6.83148, 0.01, 2.11505, 4.38353, 0.211292, -1.00939, 0.142086, -0.87696, 0.804927, -0.710775,
    0.0639688, 0.0710858, -0.087654, 0.647088,
];
const ORTHO_T: [f64; N_TOTAL] = [
    0.7333, 1.0, 1.1372, 0.5136, 0.5638, 1.6248, 1.829, 2.404, 2.105, 4.1, 7.658, 1.259, 7.589,
    3.946,
];
const ORTHO_D: [f64; N_TOTAL] = [
    1.0, 4.0, 1.0, 1.0, 2.0, 2.0, 3.0, 1.0, 3.0, 2.0, 1.0, 3.0, 1.0, 1.0,
];
const ORTHO_PHI: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.169, -0.894, -0.04, -2.072, -1.306,
];
const ORTHO_BETA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.4555, -0.4046, -0.0869, -0.4415, -0.5743,
];
const ORTHO_GAMMA: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5444, 0.6627, 0.763, 0.6587, 1.4327,
];
const ORTHO_EPS: [f64; N_TOTAL] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6366, 0.3876, 0.9437, 0.3976, 0.9626,
];

/// The residual coefficient arrays for a hydrogen type, as `(n, t, d, phi, beta, gamma, eps)`.
type ResidualParams = (
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
    &'static [f64; N_TOTAL],
);

fn residual_params(ht: HydrogenType) -> ResidualParams {
    match ht {
        HydrogenType::Normal => (
            &NORMAL_N,
            &NORMAL_T,
            &NORMAL_D,
            &NORMAL_PHI,
            &NORMAL_BETA,
            &NORMAL_GAMMA,
            &NORMAL_EPS,
        ),
        HydrogenType::Para => (
            &PARA_N,
            &PARA_T,
            &PARA_D,
            &PARA_PHI,
            &PARA_BETA,
            &PARA_GAMMA,
            &PARA_EPS,
        ),
        HydrogenType::Ortho => (
            &ORTHO_N,
            &ORTHO_T,
            &ORTHO_D,
            &ORTHO_PHI,
            &ORTHO_BETA,
            &ORTHO_GAMMA,
            &ORTHO_EPS,
        ),
    }
}

fn ideal_params(ht: HydrogenType) -> (&'static [f64], &'static [f64]) {
    match ht {
        HydrogenType::Normal => (&NORMAL_A0, &NORMAL_B0),
        HydrogenType::Para => (&PARA_A0, &PARA_B0),
        HydrogenType::Ortho => (&ORTHO_A0, &ORTHO_B0),
    }
}

/// The ideal-gas Helmholtz energy and its `tau` derivatives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdealHelmholtz {
    /// `alpha^0`.
    pub alpha: f64,
    /// `d alpha^0 / d tau`.
    pub alpha_tau: f64,
    /// `d^2 alpha^0 / d tau^2`.
    pub alpha_tau_tau: f64,
}

/// The residual Helmholtz energy and its derivatives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResidualHelmholtz {
    /// `alpha^r`.
    pub alpha: f64,
    /// `d alpha^r / d delta`.
    pub alpha_delta: f64,
    /// `d^2 alpha^r / d delta^2`.
    pub alpha_delta_delta: f64,
    /// `d^3 alpha^r / d delta^3`.
    pub alpha_delta_delta_delta: f64,
    /// `d alpha^r / d tau`.
    pub alpha_tau: f64,
    /// `d^2 alpha^r / d tau^2`.
    pub alpha_tau_tau: f64,
    /// `d^2 alpha^r / d delta d tau`.
    pub alpha_delta_tau: f64,
}

/// The ideal-gas Helmholtz energy and its derivatives.
#[must_use]
pub fn ideal(delta: f64, tau: f64, ht: HydrogenType) -> IdealHelmholtz {
    let (a0, b0) = ideal_params(ht);
    let mut alpha = delta.ln() + 1.5 * tau.ln() + a0[0] + a0[1] * tau;
    let mut da_dt = 1.5 / tau + a0[1];
    let mut d2a_dt2 = -1.5 / (tau * tau);
    for k in 2..a0.len() {
        let e = (b0[k] * tau).exp();
        let denom = 1.0 - e;
        alpha += a0[k] * denom.ln();
        da_dt += -a0[k] * b0[k] * e / denom;
        d2a_dt2 += -a0[k] * b0[k] * b0[k] * e / (denom * denom);
    }
    IdealHelmholtz {
        alpha,
        alpha_tau: da_dt,
        alpha_tau_tau: d2a_dt2,
    }
}

/// The residual Helmholtz energy and its derivatives.
#[must_use]
pub fn residual(delta: f64, tau: f64, ht: HydrogenType) -> ResidualHelmholtz {
    let (n, t, d, phi, beta, gamma, eps) = residual_params(ht);
    let mut alpha = 0.0;
    let mut da_dd = 0.0;
    let mut d2a_dd2 = 0.0;
    let mut d3a_dd3 = 0.0;
    let mut da_dt = 0.0;
    let mut d2a_dt2 = 0.0;
    let mut d2a_dd_dt = 0.0;

    // Polynomial terms.
    for i in 0..N_POLY {
        let term = n[i] * delta.powf(d[i]) * tau.powf(t[i]);
        alpha += term;
        da_dd += term * d[i] / delta;
        d2a_dd2 += term * d[i] * (d[i] - 1.0) / (delta * delta);
        d3a_dd3 += term * d[i] * (d[i] - 1.0) * (d[i] - 2.0) / (delta * delta * delta);
        da_dt += term * t[i] / tau;
        d2a_dt2 += term * t[i] * (t[i] - 1.0) / (tau * tau);
        d2a_dd_dt += term * d[i] * t[i] / (delta * tau);
    }

    // Exponential terms `n delta^d tau^t exp(-delta)`.
    for i in N_POLY..N_POLY + N_EXP {
        let term = n[i] * delta.powf(d[i]) * tau.powf(t[i]) * (-delta).exp();
        let u = d[i] / delta - 1.0;
        let u_prime = -d[i] / (delta * delta);
        let u_second = 2.0 * d[i] / (delta * delta * delta);
        alpha += term;
        da_dd += term * u;
        d2a_dd2 += term * (u * u + u_prime);
        d3a_dd3 += term * (u * u * u + 3.0 * u * u_prime + u_second);
        da_dt += term * t[i] / tau;
        d2a_dt2 += term * t[i] * (t[i] - 1.0) / (tau * tau);
        d2a_dd_dt += term * u * t[i] / tau;
    }

    // Gaussian terms `n delta^d tau^t exp(phi (delta-eps)^2 + beta (tau-gamma)^2)`.
    for i in N_POLY + N_EXP..N_TOTAL {
        let dr = delta - eps[i];
        let tr = tau - gamma[i];
        let term =
            n[i] * delta.powf(d[i]) * tau.powf(t[i]) * (phi[i] * dr * dr + beta[i] * tr * tr).exp();
        let u = d[i] / delta + 2.0 * phi[i] * dr;
        let u_prime = -d[i] / (delta * delta) + 2.0 * phi[i];
        let u_second = 2.0 * d[i] / (delta * delta * delta);
        let v = t[i] / tau + 2.0 * beta[i] * tr;
        let v_prime = -t[i] / (tau * tau) + 2.0 * beta[i];
        alpha += term;
        da_dd += term * u;
        d2a_dd2 += term * (u * u + u_prime);
        d3a_dd3 += term * (u * u * u + 3.0 * u * u_prime + u_second);
        da_dt += term * v;
        d2a_dt2 += term * (v * v + v_prime);
        d2a_dd_dt += term * u * v;
    }

    ResidualHelmholtz {
        alpha,
        alpha_delta: da_dd,
        alpha_delta_delta: d2a_dd2,
        alpha_delta_delta_delta: d3a_dd3,
        alpha_tau: da_dt,
        alpha_tau_tau: d2a_dt2,
        alpha_delta_tau: d2a_dd_dt,
    }
}

/// The molar thermodynamic properties of one hydrogen state, in SI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Properties {
    /// Compressibility factor.
    pub z: f64,
    /// Internal energy, J/mol.
    pub u: f64,
    /// Enthalpy, J/mol.
    pub h: f64,
    /// Entropy, J/(mol.K).
    pub s: f64,
    /// Isochoric heat capacity, J/(mol.K).
    pub cv: f64,
    /// Isobaric heat capacity, J/(mol.K).
    pub cp: f64,
    /// Gibbs energy, J/mol.
    pub g: f64,
}

/// The molar properties at a temperature and molar density.
#[must_use]
pub fn properties(t: f64, rho: f64, ht: HydrogenType) -> Properties {
    let delta = rho / ht.rhoc();
    let tau = ht.tc() / t;
    let id = ideal(delta, tau, ht);
    let res = residual(delta, tau, ht);

    let at = id.alpha_tau + res.alpha_tau;
    let numer = 1.0 + delta * res.alpha_delta - delta * tau * res.alpha_delta_tau;
    let denom = 1.0 + 2.0 * delta * res.alpha_delta + delta * delta * res.alpha_delta_delta;

    let z = 1.0 + delta * res.alpha_delta;
    let u = R * t * tau * at;
    let h = R * t * (1.0 + delta * res.alpha_delta + tau * at);
    let s = R * (tau * at - id.alpha - res.alpha);
    let cv = -R * tau * tau * (id.alpha_tau_tau + res.alpha_tau_tau);
    let cp = cv + R * numer * numer / denom;
    let g = R * t * (1.0 + delta * res.alpha_delta + id.alpha + res.alpha);

    Properties {
        z,
        u,
        h,
        s,
        cv,
        cp,
        g,
    }
}

/// Solve `P(rho) = p` for the molar density by Newton's method from the ideal-gas guess.
/// `p` in Pa, `rho` in mol/m³.
///
/// This finds the **dilute** root: Newton from `p/(R T)` follows whichever branch that guess
/// is on, and for a compressed liquid that is not the liquid's. See
/// [`solve_density_dense`] for the other, and [`DensityRoot`] for how a caller states which
/// it wants.
#[must_use]
pub fn solve_density(t: f64, p: f64, ht: HydrogenType) -> f64 {
    let mut rho = p / (R * t);
    for _ in 0..100 {
        let delta = rho / ht.rhoc();
        let tau = ht.tc() / t;
        let res = residual(delta, tau, ht);
        let p_calc = rho * R * t * (1.0 + delta * res.alpha_delta);
        let dpdrho =
            R * t * (1.0 + 2.0 * delta * res.alpha_delta + delta * delta * res.alpha_delta_delta);
        let step = (p_calc - p) / dpdrho;
        rho -= step;
        if step.abs() < 1e-12 * rho.abs() {
            break;
        }
    }
    rho
}

/// Solve `P(rho) = p` for the molar density on the **dense** root, or `None` where the state
/// has none within the fitted range.
///
/// **It is not the solve above and the two do not agree where both are defined.** Below the
/// critical temperature the isotherm crosses a pressure three times, and the dilute root is
/// as much a solution of `P(rho) = p` as the dense one: para-hydrogen at 14.4 K and 18.8 bar
/// has the dilute root at `Z = 1.006` and the dense root at `Z = 0.405`, and a state whose
/// pressure is above the saturation line is the dense one. Newton from the ideal-gas guess
/// reaches the first and stops.
///
/// So this brackets **from the dense side downward**: it starts at the ceiling, where the
/// pressure is above any state the equation is asked for, and walks the log density down
/// until the residual changes sign. Walking up from a dilute start would meet the vapour's
/// crossing first, which is the root this exists not to return. The bracket is then bisected,
/// which needs no derivative and cannot leave the interval.
///
/// **The refusal is a `None`, not a panic**: a pressure above what the equation gives at the
/// ceiling, or a search that reaches the dilute end without a sign change, means the dense
/// root is outside the range this equation is fitted to.
#[must_use]
pub fn solve_density_dense(t: f64, p: f64, ht: HydrogenType) -> Option<f64> {
    let ceiling = (MAXIMUM_REDUCED_DENSITY * ht.rhoc()).ln();
    let mut upper = ceiling;
    let mut upper_residual = pressure_residual(t, upper.exp(), p, ht);
    if !upper_residual.is_finite() || upper_residual < 0.0 {
        return None;
    }

    let mut lower = upper - DENSITY_EXPANSION;
    let mut lower_residual = pressure_residual(t, lower.exp(), p, ht);
    let mut bracketed = false;
    for _ in 0..MAXIMUM_BRACKET_STEPS {
        if lower_residual.is_finite() && lower_residual * upper_residual < 0.0 {
            bracketed = true;
            break;
        }
        upper = lower;
        upper_residual = lower_residual;
        lower -= DENSITY_EXPANSION;
        if lower.exp() <= MINIMUM_REDUCED_DENSITY * ht.rhoc() {
            break;
        }
        lower_residual = pressure_residual(t, lower.exp(), p, ht);
    }
    if !bracketed {
        return None;
    }

    // The residual rises with density on the dense branch, so a positive one means the trial
    // is above the root. Bisection in log density, which is monotone in the same direction.
    let (mut lo, mut hi) = (lower, upper);
    for _ in 0..MAXIMUM_BISECTION_STEPS {
        let mid = 0.5 * (lo + hi);
        if hi - lo < 1.0e-14 {
            break;
        }
        let trial = pressure_residual(t, mid.exp(), p, ht);
        if !trial.is_finite() {
            return None;
        }
        if trial > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some((0.5 * (lo + hi)).exp())
}

/// The residual Helmholtz energy in NeqSim's scaled derivative slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledResidual {
    /// `alpha^r`.
    pub ar00: f64,
    /// `delta d(alpha^r)/d(delta)`.
    pub ar01: f64,
    /// `delta^2 d^2(alpha^r)/d(delta)^2`.
    pub ar02: f64,
    /// `delta^3 d^3(alpha^r)/d(delta)^3`.
    pub ar03: f64,
    /// `tau d(alpha^r)/d(tau)`.
    pub ar10: f64,
    /// `tau delta d^2(alpha^r)/d(tau)d(delta)`.
    pub ar11: f64,
    /// `tau^2 d^2(alpha^r)/d(tau)^2`.
    pub ar20: f64,
}

/// The residual Helmholtz energy and its scaled derivatives.
#[must_use]
pub fn scaled_residual(delta: f64, tau: f64, ht: HydrogenType) -> ScaledResidual {
    let res = residual(delta, tau, ht);
    ScaledResidual {
        ar00: res.alpha,
        ar01: delta * res.alpha_delta,
        ar02: delta * delta * res.alpha_delta_delta,
        ar03: delta * delta * delta * res.alpha_delta_delta_delta,
        ar10: tau * res.alpha_tau,
        ar11: tau * delta * res.alpha_delta_tau,
        ar20: tau * tau * res.alpha_tau_tau,
    }
}

/// The critical density in NeqSim's mol/L.
fn critical_density_mol_per_l(ht: HydrogenType) -> f64 {
    ht.rhoc() / 1000.0
}

/// The pressure at a molar density, as NeqSim's `PressureLeachman`: kPa and its slope.
#[must_use]
pub fn pressure_kpa(t: f64, d: f64, ht: HydrogenType) -> (f64, f64) {
    let delta = d / critical_density_mol_per_l(ht);
    let ar = scaled_residual(delta, ht.tc() / t, ht);
    let z = 1.0 + ar.ar01;
    (d * R * t * z, R * t * (1.0 + 2.0 * ar.ar01 + ar.ar02))
}

/// NeqSim's `DensityLeachman(0)`: the log-volume Newton on the gas or single root.
///
/// Returns the density in mol/L and the class's error flag. A failed solve returns the
/// ideal-gas density with the flag set, as the class does; it does not refuse.
// The class's `vlog < -7 || vlog > 100` test, which is false for NaN; a range containment
// is true for NaN and would take the restart branch instead.
#[allow(clippy::manual_range_contains)]
#[must_use]
pub fn density_leachman(t: f64, p_kpa: f64, ht: HydrogenType) -> (f64, bool) {
    const EPSILON: f64 = 1.0e-15;
    const TOLERANCE: f64 = 1.0e-7;
    if p_kpa < EPSILON {
        return (0.0, false);
    }
    let dc = critical_density_mol_per_l(ht);
    let plog = p_kpa.ln();
    let mut density = p_kpa / (R * t);
    let mut vlog = -density.ln();
    let mut n_fail = 0;
    let mut i_fail = false;
    let mut ierr = false;
    for it in 1..=50 {
        if vlog < -7.0 || vlog > 100.0 || it == 20 || it == 30 || it == 40 || i_fail {
            i_fail = false;
            if n_fail > 2 {
                ierr = true;
                density = p_kpa / (R * t);
            }
            n_fail += 1;
            match n_fail {
                1 => density = dc * 3.0,
                2 => density = dc * 2.5,
                3 => density = dc * 2.0,
                _ => {}
            }
            vlog = -density.ln();
        }
        density = (-vlog).exp();
        let (p_calc, dpdd) = pressure_kpa(t, density, ht);
        if dpdd < EPSILON || p_calc < EPSILON {
            let mut vinc = 0.1;
            if density > dc {
                vinc = -0.1;
            }
            if it > 5 {
                vinc /= 2.0;
            }
            if it > 10 && it < 20 {
                vinc /= 5.0;
            }
            vlog += vinc;
        } else {
            let dpdlv = -density * dpdd;
            let vdiff = (p_calc.ln() - plog) * p_calc / dpdlv;
            vlog -= vdiff;
            if vdiff.abs() < TOLERANCE {
                if dpdd < 0.0 {
                    i_fail = true;
                } else {
                    return ((-vlog).exp(), ierr);
                }
            }
        }
    }
    (p_kpa / (R * t), true)
}

/// NeqSim's `NeqSimLeachman.getLiquidMolarDensity`: the shared scan with its fallback.
///
/// The bounds are the class's, above the critical density; the first attempt is the
/// safeguarded Chebyshev/Newton scan, and a rejected candidate falls back to a
/// 2000-interval arithmetic scan. Returns `None` where the class throws.
#[must_use]
pub fn liquid_density(t: f64, p_kpa: f64, ht: HydrogenType) -> Option<f64> {
    const INITIAL_GUESS: f64 = 45.0;
    const SCAN_INTERVALS: usize = 2000;
    let dc = critical_density_mol_per_l(ht);
    let minimum = dc * (1.0 + 1.0e-8);
    let maximum = (4.0 * dc).max(1.5 * INITIAL_GUESS);
    let last_slope = Cell::new(f64::NAN);
    let pressure = |density: f64| {
        let (pressure, slope) = pressure_kpa(t, density, ht);
        last_slope.set(slope);
        pressure
    };
    let candidate = crate::reference_eos_liquid_density::solve_in(
        p_kpa,
        pressure,
        Some(|| last_slope.get()),
        minimum,
        maximum,
    );
    let tolerance = 1.0e-10_f64.max(p_kpa.abs() * 1.0e-10);
    if candidate.is_finite() {
        let (p_calc, slope) = pressure_kpa(t, candidate, ht);
        if (p_calc - p_kpa).abs() <= tolerance && slope > 0.0 {
            return Some(candidate);
        }
    }
    let step = (maximum - minimum) / SCAN_INTERVALS as f64;
    let mut upper = maximum;
    let mut upper_residual = pressure_kpa(t, upper, ht).0 - p_kpa;
    for _ in 0..SCAN_INTERVALS {
        let lower = upper - step;
        let lower_residual = pressure_kpa(t, lower, ht).0 - p_kpa;
        if upper_residual.is_finite()
            && lower_residual.is_finite()
            && opposite_signs(upper_residual, lower_residual)
        {
            let root = bisect_pressure_root(t, p_kpa, lower, upper, lower_residual, ht);
            let (_, slope) = pressure_kpa(t, root, ht);
            if slope > 0.0 {
                return Some(root);
            }
        }
        upper = lower;
        upper_residual = lower_residual;
    }
    None
}

/// The `T < Tc` gate of `NeqSimLeachman.getMolarDensity`, in mol/L.
///
/// A liquid request at or above the critical temperature takes `DensityLeachman(0)`, as
/// the class does.
#[must_use]
pub fn phase_density(t: f64, p_kpa: f64, ht: HydrogenType, liquid_requested: bool) -> Option<f64> {
    if t < ht.tc() && liquid_requested {
        liquid_density(t, p_kpa, ht)
    } else {
        Some(density_leachman(t, p_kpa, ht).0)
    }
}

/// The 15-slot property set of `propertiesLeachman`, in NeqSim's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseProperties {
    /// Pressure, kPa.
    pub pressure_kpa: f64,
    /// Compressibility factor, the kernel slot.
    pub z: f64,
    /// `dP/dD` at constant temperature, kPa/(mol/L).
    pub dpdd: f64,
    /// `d^2P/dD^2`, kPa/(mol/L)^2.
    pub d2pdd2: f64,
    /// `d^2P/dTdD`, kPa/(mol/L)/K, with the class's zero `ar[1][2]` term.
    pub d2pdtd: f64,
    /// `dP/dT` at constant density, kPa/K.
    pub dpdt: f64,
    /// Internal energy, J/mol.
    pub u: f64,
    /// Enthalpy, J/mol.
    pub h: f64,
    /// Entropy, J/(mol.K).
    pub s: f64,
    /// Isochoric heat capacity, J/(mol.K).
    pub cv: f64,
    /// Isobaric heat capacity, J/(mol.K).
    pub cp: f64,
    /// Speed of sound, m/s.
    pub w: f64,
    /// Gibbs energy, J/mol.
    pub g: f64,
    /// Joule-Thomson coefficient, K/kPa.
    pub jt: f64,
    /// Isentropic exponent.
    pub kappa: f64,
    /// Helmholtz energy, J/mol.
    pub a: f64,
    /// The scaled residual slots the fugacity coefficient reads.
    pub ar00: f64,
    /// `delta d(alpha^r)/d(delta)`.
    pub ar01: f64,
    /// `delta^2 d^2(alpha^r)/d(delta)^2`.
    pub ar02: f64,
    /// `delta^3 d^3(alpha^r)/d(delta)^3`.
    pub ar03: f64,
    /// `tau d(alpha^r)/d(tau)`.
    pub ar10: f64,
    /// `tau delta d^2(alpha^r)/d(tau)d(delta)`.
    pub ar11: f64,
    /// `tau^2 d^2(alpha^r)/d(tau)^2`.
    pub ar20: f64,
}

/// The 15-slot property set at a temperature and molar density, in NeqSim's units.
#[must_use]
pub fn phase_properties(t: f64, d: f64, ht: HydrogenType) -> PhaseProperties {
    const EPSILON: f64 = 1.0e-15;
    let delta = d / critical_density_mol_per_l(ht);
    let tau = ht.tc() / t;
    let id = ideal(delta, tau, ht);
    let ar = scaled_residual(delta, tau, ht);
    let z = 1.0 + ar.ar01;
    let rt = R * t;
    let a0_0 = id.alpha;
    let a0_1 = tau * id.alpha_tau;
    let a0_2 = tau * tau * id.alpha_tau_tau;
    let dpdd = rt * (1.0 + 2.0 * ar.ar01 + ar.ar02);
    let dpdt = d * R * (1.0 + ar.ar01 - ar.ar11);
    let d2pdtd = R * (1.0 + 2.0 * ar.ar01 + ar.ar02 - 2.0 * ar.ar11);
    let u = rt * (a0_1 + ar.ar10);
    let h = rt * (1.0 + ar.ar01 + a0_1 + ar.ar10);
    let s = R * (a0_1 + ar.ar10 - a0_0 - ar.ar00);
    let cv = -R * (a0_2 + ar.ar20);
    let (cp, d2pdd2, jt) = if d > EPSILON {
        let cp = cv + t * (dpdt / d) * (dpdt / d) / dpdd;
        let d2pdd2 = rt * (2.0 * ar.ar01 + 4.0 * ar.ar02 + ar.ar03) / d;
        let jt = (t / d * dpdt / dpdd - 1.0) / cp / d;
        (cp, d2pdd2, jt)
    } else {
        (cv + R, 0.0, 1.0e20)
    };
    let mut w_squared = 1000.0 * cp / cv * dpdd / MOLAR_MASS_G;
    if w_squared < 0.0 {
        w_squared = 0.0;
    }
    let w = w_squared.sqrt();
    PhaseProperties {
        pressure_kpa: d * rt * z,
        z,
        dpdd,
        d2pdd2,
        d2pdtd,
        dpdt,
        u,
        h,
        s,
        cv,
        cp,
        w,
        g: rt * (1.0 + ar.ar01 + a0_0 + ar.ar00),
        jt,
        kappa: w * w * MOLAR_MASS_G / (rt * 1000.0 * z),
        a: rt * (a0_0 + ar.ar00),
        ar00: ar.ar00,
        ar01: ar.ar01,
        ar02: ar.ar02,
        ar03: ar.ar03,
        ar10: ar.ar10,
        ar11: ar.ar11,
        ar20: ar.ar20,
    }
}

/// NeqSimLeachman's strict sign bracket: a zero endpoint does not bracket.
fn opposite_signs(a: f64, b: f64) -> bool {
    (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0)
}

/// NeqSimLeachman's bisection, with its pressure tolerance and density width.
fn bisect_pressure_root(
    t: f64,
    target_kpa: f64,
    lower: f64,
    upper: f64,
    lower_residual: f64,
    ht: HydrogenType,
) -> f64 {
    let tolerance = 1.0e-10_f64.max(target_kpa.abs() * 1.0e-10);
    let mut lo = lower;
    let mut hi = upper;
    let mut lo_residual = lower_residual;
    for _ in 0..100 {
        let middle = 0.5 * (lo + hi);
        let middle_residual = pressure_kpa(t, middle, ht).0 - target_kpa;
        if middle_residual.abs() <= tolerance || (hi - lo).abs() <= 1.0e-12 {
            return middle;
        }
        if opposite_signs(lo_residual, middle_residual) {
            hi = middle;
        } else {
            lo = middle;
            lo_residual = middle_residual;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            ((actual - expected) / expected).abs() <= tolerance,
            "{actual} against {expected}"
        );
    }

    #[test]
    fn density_leachman_pins_the_upstream_gas_roots() {
        let cases = [
            (HydrogenType::Normal, 0.398_571_736_423_644_24),
            (HydrogenType::Para, 0.398_573_170_898_888_66),
            (HydrogenType::Ortho, 0.398_581_585_836_475_07),
        ];
        for (ht, expected) in cases {
            let (density, ierr) = density_leachman(300.0, 1000.0, ht);
            assert!(!ierr);
            relative(density, expected, 1.0e-12);
        }
    }

    #[test]
    fn density_leachman_separates_the_two_roots() {
        let (gas, ierr) = density_leachman(14.4, 1880.0, HydrogenType::Para);
        assert!(!ierr);
        relative(gas, 15.585_515_334_747_459, 1.0e-12);
        let liquid = liquid_density(14.4, 1880.0, HydrogenType::Para).expect("dense root");
        relative(liquid, 38.710_178_425_388_86, 1.0e-12);
        let gas_props = phase_properties(14.4, gas, HydrogenType::Para);
        let liquid_props = phase_properties(14.4, liquid, HydrogenType::Para);
        relative(gas_props.z, 1.007_482_544_603_647_5, 1.0e-12);
        relative(liquid_props.z, 0.405_633_228_445_964_06, 1.0e-12);
    }

    #[test]
    fn liquid_density_finds_the_triple_point_root() {
        let density = liquid_density(13.8033, 7.042, HydrogenType::Para).expect("triple point");
        relative(density, 38.185_465_802_668_75, 1.0e-12);
        let props = phase_properties(13.8033, density, HydrogenType::Para);
        relative(props.h, -108.337_292_147_571_8, 1.0e-12);
        assert!(props.dpdd > 0.0);
    }

    #[test]
    fn liquid_density_refuses_a_state_without_a_stable_root() {
        assert_eq!(liquid_density(20.0, 1.0e11, HydrogenType::Para), None);
    }

    #[test]
    fn phase_density_takes_the_gas_root_at_and_above_the_critical_temperature() {
        let gas = phase_density(400.0, 10_000.0, HydrogenType::Normal, false).expect("gas");
        let liquid = phase_density(400.0, 10_000.0, HydrogenType::Normal, true).expect("gas");
        assert_eq!(gas, liquid);
    }

    #[test]
    fn phase_properties_agree_with_the_si_properties() {
        let (density, _) = density_leachman(300.0, 1000.0, HydrogenType::Normal);
        let phase = phase_properties(300.0, density, HydrogenType::Normal);
        let si = properties(300.0, density * 1000.0, HydrogenType::Normal);
        relative(phase.z, si.z, 1.0e-12);
        relative(phase.u, si.u, 1.0e-12);
        relative(phase.h, si.h, 1.0e-12);
        relative(phase.s, si.s, 1.0e-12);
        relative(phase.cv, si.cv, 1.0e-12);
        relative(phase.cp, si.cp, 1.0e-12);
        relative(phase.g, si.g, 1.0e-12);
    }
}
