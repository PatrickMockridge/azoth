//! The GERG-2008 ammonia extension's arithmetic, as NeqSim's `GERG2008NH3` carries it.
//!
//! The extension adds two blocks to the base Helmholtz kernel: the Gao et al. (2020)
//! 20-term reference equation for pure ammonia, evaluated at the mixture's reduced
//! density and temperature and weighted by the ammonia fraction; and the GBS departure
//! functions for Ar+NH3 and H2+NH3, whose non-integer density exponents and quadratic
//! tau-Gaussian damping cannot be expressed in the parent's departure arrays.
//!
//! Both blocks fill the same `ar[tau-order][delta-order]` table the base kernel fills,
//! in its scaled convention: `ar[0][k] = delta^k d^k/delta^k`, `ar[k][0] = tau^k
//! d^k/dtau^k`.

use crate::gerg2008_nh3_data::{GaoRules, Nh3Departure};

const EPSILON: f64 = 1e-15;

/// Add the pure-ammonia Gao residual and its derivatives, weighted by the ammonia
/// fraction.
pub(crate) fn gao_terms(
    ar: &mut [[f64; 4]; 4],
    del: f64,
    tau: f64,
    xi: f64,
    itau: bool,
    rules: &GaoRules,
) {
    if xi <= EPSILON {
        return;
    }
    let lntau = tau.ln();
    let del2 = del * del;
    let delp = [1.0, del, del2, del2 * del, del2 * del2];
    let exp_del1 = (-del).exp();
    let exp_del2 = (-del2).exp();

    // Power terms: five polynomial and three exponential.
    for k in 0..8 {
        let d = f64::from(rules.pow_d[k]);
        let t = rules.pow_t[k];
        let mut ndt = xi * rules.pow_n[k] * delp[rules.pow_d[k] as usize] * (t * lntau).exp();
        if rules.pow_l[k] == 0 {
            ar[0][1] += ndt * d;
            ar[0][2] += ndt * d * (d - 1.0);
            if itau {
                ar[0][0] += ndt;
                ar[1][0] += ndt * t;
                ar[2][0] += ndt * t * (t - 1.0);
                ar[1][1] += ndt * t * d;
                ar[1][2] += ndt * t * d * (d - 1.0);
                ar[0][3] += ndt * d * (d - 1.0) * (d - 2.0);
            }
        } else {
            let l = rules.pow_l[k];
            ndt *= if l == 1 { exp_del1 } else { exp_del2 };
            let ex = f64::from(l) * delp[l as usize];
            let ex2 = d - ex;
            let ex3 = ex2 * (ex2 - 1.0);
            ar[0][1] += ndt * ex2;
            ar[0][2] += ndt * (ex3 - f64::from(l) * ex);
            if itau {
                ar[0][0] += ndt;
                ar[1][0] += ndt * t;
                ar[2][0] += ndt * t * (t - 1.0);
                ar[1][1] += ndt * t * ex2;
                ar[1][2] += ndt * t * (ex3 - f64::from(l) * ex);
                ar[0][3] += ndt
                    * (ex3 * (ex2 - 2.0) - ex * (3.0 * ex2 - 3.0 + f64::from(l)) * f64::from(l));
            }
        }
    }

    // Gaussian terms.
    for k in 0..10 {
        let d = f64::from(rules.gauss_d[k]);
        let t = rules.gauss_t[k];
        let eta = rules.gauss_eta[k];
        let eps = rules.gauss_eps[k];
        let bet = rules.gauss_beta[k];
        let gam = rules.gauss_gamma[k];
        let d_diff = del - eps;
        let t_diff = tau - gam;
        let sig_del = (-eta * d_diff * d_diff).exp();
        let sig_tau = (-bet * t_diff * t_diff).exp();
        let ndt = xi
            * rules.gauss_n[k]
            * delp[rules.gauss_d[k] as usize]
            * (t * lntau).exp()
            * sig_del
            * sig_tau;
        let cij0 = -eta * del2;
        let eij0 = 2.0 * eta * eps * del;
        let xid = d + 2.0 * cij0 + eij0;
        let xi2 = xid * xid - d + 2.0 * cij0;
        ar[0][1] += ndt * xid;
        ar[0][2] += ndt * xi2;
        if itau {
            let omega = t - 2.0 * bet * tau * t_diff;
            let omega2 = omega * omega - t - 2.0 * bet * tau * tau;
            ar[0][0] += ndt;
            ar[1][0] += ndt * omega;
            ar[2][0] += ndt * omega2;
            ar[1][1] += ndt * omega * xid;
            ar[1][2] += ndt * omega * xi2;
            ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d);
        }
    }

    // GaoB near-critical terms.
    for k in 0..2 {
        let d = f64::from(rules.b_d[k]);
        let t = rules.b_t[k];
        let eta = rules.b_eta[k];
        let eps = rules.b_eps[k];
        let bet = rules.b_beta[k];
        let gam = rules.b_gamma[k];
        let b = rules.b_b[k];
        let d_diff = del - eps;
        let t_diff = tau - gam;
        let psi_del = (eta * d_diff * d_diff).exp();
        let big_d = b + bet * t_diff * t_diff;
        let psi_tau = (1.0 / big_d).exp();
        let ndt =
            xi * rules.b_n[k] * delp[rules.b_d[k] as usize] * (t * lntau).exp() * psi_del * psi_tau;
        let cij0 = eta * del2;
        let eij0 = -2.0 * eta * eps * del;
        let xid = d + 2.0 * cij0 + eij0;
        let xi2 = xid * xid - d + 2.0 * cij0;
        ar[0][1] += ndt * xid;
        ar[0][2] += ndt * xi2;
        if itau {
            let big_d2 = big_d * big_d;
            let big_d3 = big_d2 * big_d;
            let dhdtau = -2.0 * bet * t_diff / big_d2;
            let ct = t + tau * dhdtau;
            let d2hdtau2 = -2.0 * bet / big_d2 + 8.0 * bet * bet * t_diff * t_diff / big_d3;
            let dctdtau = dhdtau + tau * d2hdtau2;
            let ct2 = ct * ct - ct + tau * dctdtau;
            ar[0][0] += ndt;
            ar[1][0] += ndt * ct;
            ar[2][0] += ndt * ct2;
            ar[1][1] += ndt * ct * xid;
            ar[1][2] += ndt * ct * xi2;
            ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d);
        }
    }
}

/// Add the GBS departure functions for the ammonia pairs.
pub(crate) fn nh3_departure(
    ar: &mut [[f64; 4]; 4],
    del: f64,
    tau: f64,
    x: &[f64],
    itau: bool,
    dep: &Nh3Departure,
) {
    let xi = x[dep.nh3_index];
    if xi <= EPSILON {
        return;
    }
    let lndel = del.ln();
    let lntau = tau.ln();
    let del2 = del * del;

    for pair in &dep.pairs {
        let xj = x[pair.lower];
        if xj <= EPSILON {
            continue;
        }
        let xijf = xj * xi * pair.fij;

        for k in 0..pair.kpol {
            let d = pair.pol_d[k];
            let t = pair.pol_t[k];
            let ndt = xijf * pair.pol_n[k] * (d * lndel + t * lntau).exp();
            ar[0][1] += ndt * d;
            ar[0][2] += ndt * d * (d - 1.0);
            if itau {
                ar[0][0] += ndt;
                ar[1][0] += ndt * t;
                ar[2][0] += ndt * t * (t - 1.0);
                ar[1][1] += ndt * t * d;
                ar[1][2] += ndt * t * d * (d - 1.0);
                ar[0][3] += ndt * d * (d - 1.0) * (d - 2.0);
            }
        }

        for k in 0..pair.kgbs {
            let d = pair.gbs_d[k];
            let t = pair.gbs_t[k];
            let eta = pair.gbs_eta[k];
            let eps = pair.gbs_eps[k];
            let bet = pair.gbs_beta[k];
            let gam = pair.gbs_gamma[k];
            let d_diff = del - eps;
            let t_diff = tau - gam;
            let sig_del = (-eta * d_diff * d_diff).exp();
            let sig_tau = (-bet * t_diff * t_diff).exp();
            let ndt = xijf * pair.gbs_n[k] * (d * lndel + t * lntau).exp() * sig_del * sig_tau;
            let cij0 = -eta * del2;
            let eij0 = 2.0 * eta * eps * del;
            let xid = d + 2.0 * cij0 + eij0;
            let xi2 = xid * xid - d + 2.0 * cij0;
            ar[0][1] += ndt * xid;
            ar[0][2] += ndt * xi2;
            if itau {
                let omega = t - 2.0 * bet * tau * t_diff;
                let omega2 = omega * omega - t - 2.0 * bet * tau * tau;
                ar[0][0] += ndt;
                ar[1][0] += ndt * omega;
                ar[2][0] += ndt * omega2;
                ar[1][1] += ndt * omega * xid;
                ar[1][2] += ndt * omega * xi2;
                ar[0][3] += ndt * (xid * (xi2 - 2.0 * (d + 2.0 * cij0)) + 2.0 * d);
            }
        }
    }
}
