//! The AGA8-DETAIL equation of state, as NeqSim's `DETAIL` carries it.
//!
//! The detailed characterization method of AGA Report No. 8: a virial expansion with
//! eighteen second-virial terms and the residual terms 13 to 58, reduced by the
//! composition-dependent `K3` and `U`. Native units are NeqSim's: temperature in K,
//! density in mol/L, pressure in kPa, and `R = 8.31451` J/(mol.K). The tables live in
//! [`crate::aga8_detail_data`]; this module is the arithmetic.

// The 1-indexed arrays mirror NeqSim's Fortran-style indices so the port reads against
// the source; an iterator rewrite would obscure that correspondence.
#![allow(clippy::needless_range_loop)]

use crate::aga8_detail_data as data;

/// The equation's gas constant, J/(mol.K).
pub const RDETAIL: f64 = data::RDETAIL;

/// The number of components.
pub const NCDETAIL: usize = data::NCDETAIL;

/// The component names, indexed as DETAIL's does (index 0 is unused).
pub const COMPONENT_NAMES: [&str; NCDETAIL + 1] = [
    "",
    "methane",
    "nitrogen",
    "CO2",
    "ethane",
    "propane",
    "i-butane",
    "n-butane",
    "i-pentane",
    "n-pentane",
    "n-hexane",
    "n-heptane",
    "n-octane",
    "n-nonane",
    "nC10",
    "hydrogen",
    "oxygen",
    "CO",
    "water",
    "H2S",
    "helium",
    "argon",
];

/// The component index for a name, or `None` if the name is not a DETAIL component.
#[must_use]
pub fn component_index(name: &str) -> Option<usize> {
    COMPONENT_NAMES.iter().position(|c| *c == name)
}

/// The composition terms `xTermsDetail` computes: `K3`, the eighteen second-virial
/// coefficients `Bs`, and the residual-term coefficients `Csn`.
#[derive(Debug, Clone)]
pub struct Terms {
    /// The reduced density scale.
    pub k3: f64,
    /// The second-virial terms, index 1..18.
    pub bs: [f64; 19],
    /// The residual-term coefficients, index 13..58.
    pub csn: [f64; 59],
}

/// The molar mass of a composition, g/mol.
#[must_use]
pub fn molar_mass(x: &[f64; NCDETAIL + 1]) -> f64 {
    let mut mm = 0.0;
    for i in 1..=NCDETAIL {
        mm += x[i] * data::MMIDETAIL[i];
    }
    mm
}

/// `xTermsDetail`: the composition terms, recomputed rather than cached.
#[must_use]
pub fn x_terms(x: &[f64; NCDETAIL + 1]) -> Terms {
    let mut k3 = 0.0;
    let mut u = 0.0;
    let mut g = 0.0;
    let mut q = 0.0;
    let mut f = 0.0;
    let mut bs = [0.0; 19];
    for i in 1..=NCDETAIL {
        if x[i] > 0.0 {
            let xi2 = x[i] * x[i];
            k3 += x[i] * data::KI25[i];
            u += x[i] * data::EI25[i];
            g += x[i] * data::GI[i];
            q += x[i] * data::QI[i];
            f += xi2 * data::FI[i];
            for n in 1..=18 {
                bs[n] += xi2 * data::BSNIJ2[i][i][n];
            }
        }
    }
    k3 *= k3;
    u *= u;
    for i in 1..NCDETAIL {
        if x[i] > 0.0 {
            for j in (i + 1)..=NCDETAIL {
                if x[j] > 0.0 {
                    let xij = 2.0 * x[i] * x[j];
                    k3 += xij * data::KIJ5[i][j];
                    u += xij * data::UIJ5[i][j];
                    g += xij * data::GIJ5[i][j];
                    for n in 1..=18 {
                        bs[n] += xij * data::BSNIJ2[i][j][n];
                    }
                }
            }
        }
    }
    let k3 = k3.powf(0.6);
    let u = u.powf(0.2);
    let q2 = q * q;
    let mut csn = [0.0; 59];
    for n in 13..=58 {
        let mut coefficient = data::AN[n] * u.powf(data::UN[n]);
        if data::GN[n] == 1 {
            coefficient *= g;
        }
        if data::QN[n] == 1 {
            coefficient *= q2;
        }
        if data::FN[n] == 1 {
            coefficient *= f;
        }
        csn[n] = coefficient;
    }
    Terms { k3, bs, csn }
}

/// `Alpha0Detail`: the ideal-gas Helmholtz energy and its temperature derivatives.
///
/// `a0[0]` is J/mol, `a0[1]` is J/(mol.K), and `a0[2]` is `T` times the second
/// temperature derivative, J/(mol.K).
#[must_use]
pub fn alpha0_detail(t: f64, d: f64, x: &[f64; NCDETAIL + 1]) -> [f64; 3] {
    let log_d = if d > data::EPSILON {
        d.ln()
    } else {
        data::EPSILON.ln()
    };
    let log_t = t.ln();
    let mut a0 = [0.0; 3];
    for i in 1..=NCDETAIL {
        if x[i] > 0.0 {
            let log_xd = log_d + x[i].ln();
            let mut sum_hyp0 = 0.0;
            let mut sum_hyp1 = 0.0;
            let mut sum_hyp2 = 0.0;
            for j in 4..=7 {
                if data::TH0I[i][j] > 0.0 {
                    let th0t = data::TH0I[i][j] / t;
                    let ep = th0t.exp();
                    let em = 1.0 / ep;
                    let hsn = (ep - em) / 2.0;
                    let hcn = (ep + em) / 2.0;
                    if j == 4 || j == 6 {
                        let log_hyp = hsn.abs().ln();
                        sum_hyp0 += data::N0I[i][j] * log_hyp;
                        sum_hyp1 += data::N0I[i][j] * (log_hyp - th0t * hcn / hsn);
                        sum_hyp2 += data::N0I[i][j] * (th0t / hsn).powi(2);
                    } else {
                        let log_hyp = hcn.abs().ln();
                        sum_hyp0 += -data::N0I[i][j] * log_hyp;
                        sum_hyp1 += -data::N0I[i][j] * (log_hyp - th0t * hsn / hcn);
                        sum_hyp2 += data::N0I[i][j] * (th0t / hcn).powi(2);
                    }
                }
            }
            a0[0] += x[i]
                * (log_xd + data::N0I[i][1] + data::N0I[i][2] / t - data::N0I[i][3] * log_t
                    + sum_hyp0);
            a0[1] += x[i] * (log_xd + data::N0I[i][1] - data::N0I[i][3] * (1.0 + log_t) + sum_hyp1);
            a0[2] += -x[i] * (data::N0I[i][3] + sum_hyp2);
        }
    }
    a0[0] *= RDETAIL * t;
    a0[1] *= RDETAIL;
    a0[2] *= RDETAIL;
    a0
}

/// `AlpharDetail`: the residual Helmholtz energy and its derivatives at `(T, D, x)`.
///
/// `ar[0][k]` is J/mol (`D**k * d**k ar/dD**k` for `k > 0`), `ar[1][0]` is J/(mol.K),
/// `ar[1][1]` is J/(mol.K), and `ar[2][0]` is `T` times the second temperature
/// derivative, J/(mol.K). `itau` asks for the temperature derivatives; the density
/// derivatives are always computed.
#[must_use]
pub fn alphar_detail(itau: bool, t: f64, d: f64, terms: &Terms) -> [[f64; 4]; 4] {
    let mut ar = [[0.0; 4]; 4];
    let mut tun = [0.0; 59];
    for n in 1..=58 {
        tun[n] = t.powf(-data::UN[n]);
    }
    let d_red = terms.k3 * d;
    let mut dknn = [0.0; 10];
    dknn[0] = 1.0;
    for n in 1..=9 {
        dknn[n] = d_red * dknn[n - 1];
    }
    let mut expn = [0.0; 5];
    expn[0] = 1.0;
    for n in 1..=4 {
        expn[n] = (-dknn[n]).exp();
    }
    let rt = RDETAIL * t;

    let mut sum_b = [0.0; 59];
    let mut sum0 = [0.0; 59];
    let mut coef_d1 = [0.0; 59];
    let mut coef_d2 = [0.0; 59];
    let mut coef_d3 = [0.0; 59];
    let mut coef_t1 = [0.0; 59];
    let mut coef_t2 = [0.0; 59];
    for n in 1..=58 {
        coef_t1[n] = RDETAIL * (data::UN[n] - 1.0);
        coef_t2[n] = coef_t1[n] * data::UN[n];
        if n <= 18 {
            let mut sum = terms.bs[n] * d;
            if n >= 13 {
                sum += -terms.csn[n] * d_red;
            }
            sum_b[n] = sum * tun[n];
        }
        if n >= 13 {
            sum0[n] =
                terms.csn[n] * dknn[data::BN[n] as usize] * tun[n] * expn[data::KN[n] as usize];
            let bkd = data::BN[n] as f64 - data::KN[n] as f64 * dknn[data::KN[n] as usize];
            let ckd = (data::KN[n] as f64).powi(2) * dknn[data::KN[n] as usize];
            coef_d1[n] = bkd;
            coef_d2[n] = bkd * (bkd - 1.0) - ckd;
            coef_d3[n] = (bkd - 2.0) * coef_d2[n] + ckd * (1.0 - data::KN[n] as f64 - 2.0 * bkd);
        }
    }
    for n in 1..=58 {
        let s0 = sum0[n] + sum_b[n];
        let s1 = sum0[n] * coef_d1[n] + sum_b[n];
        let s2 = sum0[n] * coef_d2[n];
        let s3 = sum0[n] * coef_d3[n];
        ar[0][0] += rt * s0;
        ar[0][1] += rt * s1;
        ar[0][2] += rt * s2;
        ar[0][3] += rt * s3;
        if itau {
            ar[1][0] -= coef_t1[n] * s0;
            ar[1][1] -= coef_t1[n] * s1;
            ar[2][0] += coef_t2[n] * s0;
        }
    }
    ar
}

/// `PressureDetail`: pressure (kPa), compressibility and `dP/dD` at `(T, D, x)`.
#[must_use]
pub fn pressure_detail(t: f64, d: f64, terms: &Terms) -> (f64, f64, f64) {
    let ar = alphar_detail(false, t, d, terms);
    let z = 1.0 + ar[0][1] / (RDETAIL * t);
    let p = d * RDETAIL * t * z;
    let dpdd = RDETAIL * t + 2.0 * ar[0][1] + ar[0][2];
    (p, z, dpdd)
}

/// `DensityDetail`: the density (mol/L) at `(T, P)`, and the class's `ierr`.
#[must_use]
pub fn density_detail(t: f64, p_kpa: f64, terms: &Terms) -> (f64, bool) {
    if p_kpa.abs() < data::EPSILON {
        return (0.0, false);
    }
    let ideal = p_kpa / RDETAIL / t;
    let mut d = ideal;
    let plog = p_kpa.ln();
    let mut vlog = -d.ln();
    for _ in 1..=20 {
        if !(-7.0..=100.0).contains(&vlog) {
            return (ideal, true);
        }
        d = (-vlog).exp();
        let (p2, _z, dpddsave) = pressure_detail(t, d, terms);
        if dpddsave < data::EPSILON || p2 < data::EPSILON {
            vlog += 0.1;
        } else {
            let dpdlv = -d * dpddsave;
            let vdiff = (p2.ln() - plog) * p2 / dpdlv;
            vlog -= vdiff;
            if vdiff.abs() < 1.0e-7 {
                return ((-vlog).exp(), false);
            }
        }
    }
    (ideal, true)
}

/// The full property set at a temperature (K), density (mol/L) and composition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Properties {
    /// Pressure, kPa.
    pub pressure_kpa: f64,
    /// Compressibility factor.
    pub z: f64,
    /// First pressure derivative with respect to density, `kPa/(mol/L)`.
    pub dpdd: f64,
    /// Second pressure derivative with respect to density, `kPa/(mol/L)^2`.
    pub d2pdd2: f64,
    /// Mixed second pressure derivative, `kPa/(mol/L)/K`.
    pub d2pdtd: f64,
    /// Pressure derivative with respect to temperature at constant density, kPa/K.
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
}

/// `PropertiesDetail` at `(T, D, x)`, in the class's units.
#[must_use]
pub fn properties_detail(t: f64, d: f64, x: &[f64; NCDETAIL + 1], terms: &Terms) -> Properties {
    let mm = molar_mass(x);
    let a0 = alpha0_detail(t, d, x);
    let ar = alphar_detail(true, t, d, terms);
    let rt = RDETAIL * t;
    let z = 1.0 + ar[0][1] / rt;
    let pressure_kpa = d * rt * z;
    let dpdd = rt + 2.0 * ar[0][1] + ar[0][2];
    let dpdt = d * RDETAIL + d * ar[1][1];
    let h_helmholtz = a0[0] + ar[0][0];
    let s = -a0[1] - ar[1][0];
    let u = h_helmholtz + t * s;
    let cv = -(a0[2] + ar[2][0]);
    let (h, g, cp, d2pdd2, jt) = if d > data::EPSILON {
        let h = u + pressure_kpa / d;
        let g = h_helmholtz + pressure_kpa / d;
        let cp = cv + t * (dpdt / d).powi(2) / dpdd;
        let d2pdd2 = (2.0 * ar[0][1] + 4.0 * ar[0][2] + ar[0][3]) / d;
        let jt = (t / d * dpdt / dpdd - 1.0) / cp / d;
        (h, g, cp, d2pdd2, jt)
    } else {
        (u + rt, h_helmholtz + rt, cv + RDETAIL, 0.0, 1.0e20)
    };
    let mut w = 1000.0 * cp / cv * dpdd / mm;
    if w < 0.0 {
        w = 0.0;
    }
    let w = w.sqrt();
    let kappa = w * w * mm / (rt * 1000.0 * z);
    Properties {
        pressure_kpa,
        z,
        dpdd,
        d2pdd2,
        d2pdtd: 0.0,
        dpdt,
        u,
        h,
        s,
        cv,
        cp,
        w,
        g,
        jt,
        kappa,
    }
}
