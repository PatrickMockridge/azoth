//! The GERG-2008 multi-fluid Helmholtz equation of state, as NeqSim's `GERG2008`
//! carries it.
//!
//! GERG-2008 (Kunz and Wagner 2012) is the 21-component wide-range mixture model for
//! natural gas: a mixture Helmholtz energy in reduced variables `tau = Tr/T`,
//! `delta = D/Dr` with the reducing temperature and density `(Tr, Dr)` a composition
//! average over binary interaction parameters, plus a pairwise departure contribution.
//! The coefficients live in [`crate::gerg2008_data`]; this module is the arithmetic.
//!
//! Native units are NeqSim's: temperature in K, density in mol/L, pressure in kPa, and
//! `R = 8.314472` J/(mol.K). The model layer converts to the molar SI convention.

// The 1-indexed loops mirror NeqSim's Fortran-style array indices so the port reads
// against the source; an iterator rewrite would obscure that correspondence.
#![allow(clippy::needless_range_loop)]

use std::cell::Cell;
use std::sync::OnceLock;

use crate::gerg2008_data as data;
use crate::gerg2008_nh3_data::{GaoRules, Nh3Departure};

/// The gas constant of the equation, J/(mol.K).
pub const R: f64 = data::R;

/// The base model's component count, NeqSim's `GERG2008.NcGERG`.
pub const NCOMP: usize = data::NCOMP;

/// The largest component set any model carries: the base 21 plus ammonia.
pub const MAX_COMPONENTS: usize = 22;

/// The component names, indexed as NeqSim's GERG-2008 does (index 0 is unused).
pub const COMPONENT_NAMES: [&str; MAX_COMPONENTS + 1] = [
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
    "ammonia",
];

const EPSILON: f64 = 1e-15;

/// The coefficient tables a `SetupGERG()` fills: the pure-fluid and ideal-gas data, the
/// binary reducing parameters and the pairwise departure tables, plus the blocks a
/// component-set extension adds.
///
/// NeqSim's subclasses assign their coefficient arrays in place, so a subclass is a second
/// value of this type: the base set is the parent's 21 components, the hydrogen set changes
/// only pair tables, and the ammonia set adds a 22nd component and its own term families.
#[derive(Clone)]
pub struct Tables {
    /// The number of components the set carries.
    pub ncomp: usize,
    /// The molar masses, g/mol.
    pub mm: Box<[f64; 23]>,
    /// The critical densities, mol/L.
    pub dc: Box<[f64; 23]>,
    /// The critical temperatures, K.
    pub tc: Box<[f64; 23]>,
    /// The number of polynomial pure-fluid terms per component.
    pub kpol: Box<[i32; 23]>,
    /// The number of exponential pure-fluid terms per component.
    pub kexp: Box<[i32; 23]>,
    /// The pure-fluid exponential density exponents.
    pub coik: Box<[[i32; 25]; 23]>,
    /// The pure-fluid density exponents.
    pub doik: Box<[[i32; 25]; 23]>,
    /// The pure-fluid temperature exponents.
    pub toik: Box<[[f64; 25]; 23]>,
    /// The pure-fluid amplitudes.
    pub noik: Box<[[f64; 25]; 23]>,
    /// The ideal-gas amplitudes.
    pub n0i: Box<[[f64; 8]; 23]>,
    /// The ideal-gas characteristic temperatures.
    pub th0i: Box<[[f64; 8]; 23]>,
    /// The binary reducing volume parameter, squared.
    pub bvij: Box<[[f64; 23]; 23]>,
    /// The binary reducing volume parameter.
    pub gvij: Box<[[f64; 23]; 23]>,
    /// The binary reducing temperature parameter, squared.
    pub btij: Box<[[f64; 23]; 23]>,
    /// The binary reducing temperature parameter.
    pub gtij: Box<[[f64; 23]; 23]>,
    /// The departure-function factor for a pair.
    pub fij: Box<[[f64; 23]; 23]>,
    /// The departure model of a pair, `-1` for none.
    pub mnumb: Box<[[i32; 23]; 23]>,
    /// The number of polynomial terms in each departure model.
    pub kpolij: Box<[i32; 15]>,
    /// The number of exponential terms in each departure model.
    pub kexpij: Box<[i32; 15]>,
    /// The departure-function amplitudes.
    pub nijk: Box<[[f64; 13]; 15]>,
    /// The departure-function density exponents.
    pub dijk: Box<[[i32; 13]; 15]>,
    /// The departure-function temperature exponents.
    pub tijk: Box<[[f64; 13]; 15]>,
    /// The departure-function delta-Gaussian widths.
    pub cijk: Box<[[f64; 13]; 15]>,
    /// The departure-function delta centres.
    pub eijk: Box<[[f64; 13]; 15]>,
    /// The departure-function tau offsets.
    pub gijk: Box<[[f64; 13]; 15]>,
    /// The ammonia reference-equation block, present only on the 22-component set.
    pub gao: Option<Box<GaoRules>>,
    /// The ammonia departure block, present only on the 22-component set.
    pub nh3_dep: Option<Box<Nh3Departure>>,
}

/// The base GERG-2008 table set, as NeqSim's `GERG2008.SetupGERG()` leaves it.
#[must_use]
pub fn base_tables() -> &'static Tables {
    static BASE: OnceLock<Tables> = OnceLock::new();
    BASE.get_or_init(|| Tables {
        ncomp: data::NCOMP,
        mm: Box::new(data::MM),
        dc: Box::new(data::DC),
        tc: Box::new(data::TC),
        kpol: Box::new(data::KPOL),
        kexp: Box::new(data::KEXP),
        coik: Box::new(data::COIK),
        doik: Box::new(data::DOIK),
        toik: Box::new(data::TOIK),
        noik: Box::new(data::NOIK),
        n0i: Box::new(data::N0I),
        th0i: Box::new(data::TH0I),
        bvij: Box::new(data::BVIJ),
        gvij: Box::new(data::GVIJ),
        btij: Box::new(data::BTIJ),
        gtij: Box::new(data::GTIJ),
        fij: Box::new(data::FIJ),
        mnumb: Box::new(data::MNUMB),
        kpolij: Box::new(data::KPOLIJ),
        kexpij: Box::new(data::KEXPIJ),
        nijk: Box::new(data::NIJK),
        dijk: Box::new(data::DIJK),
        tijk: Box::new(data::TIJK),
        cijk: Box::new(data::CIJK),
        eijk: Box::new(data::EIJK),
        gijk: Box::new(data::GIJK),
        gao: None,
        nh3_dep: None,
    })
}

/// The component index for a name, or `None` if the name is not a GERG-2008 component.
#[must_use]
pub fn component_index(name: &str) -> Option<usize> {
    COMPONENT_NAMES.iter().position(|c| *c == name)
}

/// The molar thermodynamic state of one GERG-2008 mixture at `(T, D, x)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Properties {
    /// Pressure, kPa.
    pub pressure_kpa: f64,
    /// Compressibility factor.
    pub z: f64,
    /// The pressure's density derivative, kPa/(mol/L).
    pub dpdd: f64,
    /// The pressure's second density derivative, kPa/(mol/L)^2.
    pub d2pdd2: f64,
    /// The pressure's temperature derivative at constant density, kPa/K.
    pub dpdt: f64,
    /// The mixed second derivative, kPa/(mol/L)/K.
    pub d2pdtd: f64,
    /// The Joule-Thomson coefficient, K/kPa.
    pub jt: f64,
    /// The isentropic exponent, dimensionless.
    pub kappa: f64,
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
    /// Speed of sound, m/s.
    pub w: f64,
}

/// The reducing temperature and density `(Tr, Dr)` of a composition.
///
/// `x` is 1-indexed, length `MAX_COMPONENTS + 1`, summing to one.
#[must_use]
pub fn reducing_parameters(x: &[f64], tables: &Tables) -> (f64, f64) {
    let mut tr = 0.0;
    let mut vr = 0.0;
    for i in 1..=tables.ncomp {
        if x[i] > EPSILON {
            let mut f = 1.0;
            for j in i..=tables.ncomp {
                if x[j] > EPSILON {
                    let xij = f * (x[i] * x[j]) * (x[i] + x[j]);
                    vr += xij * tables.gvij[i][j] / (tables.bvij[i][j] * x[i] + x[j]);
                    tr += xij * tables.gtij[i][j] / (tables.btij[i][j] * x[i] + x[j]);
                    f = 2.0;
                }
            }
        }
    }
    let dr = if vr > EPSILON { 1.0 / vr } else { 0.0 };
    (tr, dr)
}

/// The ideal-gas Helmholtz energy and its first two `tau` derivatives, as `a0 = [alpha0,
/// tau*d(alpha0)/dtau, tau^2*d^2(alpha0)/dtau^2]`.
#[must_use]
pub fn alpha0(t: f64, d: f64, x: &[f64], tables: &Tables) -> [f64; 3] {
    let log_d = if d > EPSILON { d.ln() } else { EPSILON.ln() };
    let log_t = t.ln();
    let mut a0 = [0.0; 3];
    for i in 1..=tables.ncomp {
        if x[i] > EPSILON {
            let log_xd = log_d + x[i].ln();
            let mut sum_hyp0 = 0.0;
            let mut sum_hyp1 = 0.0;
            let mut sum_hyp2 = 0.0;
            for j in 4..=7 {
                if tables.th0i[i][j] > EPSILON {
                    let th0t = tables.th0i[i][j] / t;
                    let ep = th0t.exp();
                    let em = 1.0 / ep;
                    let hsn = (ep - em) / 2.0;
                    let hcn = (ep + em) / 2.0;
                    if j == 4 || j == 6 {
                        let log_hyp = hsn.abs().ln();
                        sum_hyp0 += tables.n0i[i][j] * log_hyp;
                        sum_hyp1 += tables.n0i[i][j] * th0t * hcn / hsn;
                        sum_hyp2 += tables.n0i[i][j] * (th0t / hsn) * (th0t / hsn);
                    } else {
                        let log_hyp = hcn.abs().ln();
                        sum_hyp0 -= tables.n0i[i][j] * log_hyp;
                        sum_hyp1 -= tables.n0i[i][j] * th0t * hsn / hcn;
                        sum_hyp2 += tables.n0i[i][j] * (th0t / hcn) * (th0t / hcn);
                    }
                }
            }
            a0[0] += x[i]
                * (log_xd + tables.n0i[i][1] + tables.n0i[i][2] / t - tables.n0i[i][3] * log_t
                    + sum_hyp0);
            a0[1] += x[i] * (tables.n0i[i][3] + tables.n0i[i][2] / t + sum_hyp1);
            a0[2] += -x[i] * (tables.n0i[i][3] + sum_hyp2);
        }
    }
    a0
}

/// The tau-dependent coefficient parts, `taup[i][k] = noik * tau^toik`, with the GERG-2008
/// short-form sharing of the propane exponents.
fn t_terms(lntau: f64, x: &[f64], tables: &Tables, taup: &mut [[f64; 25]; MAX_COMPONENTS + 1]) {
    let mut taup0 = [0.0; 13];
    for k in 1..=(tables.kpol[5] + tables.kexp[5]) as usize {
        taup0[k] = (tables.toik[5][k] * lntau).exp();
    }
    for i in 1..=tables.ncomp {
        if x[i] > EPSILON {
            let short = i > 4 && i != 15 && i != 18 && i != 20;
            for k in 1..=(tables.kpol[i] + tables.kexp[i]) as usize {
                if short {
                    taup[i][k] = tables.noik[i][k] * taup0[k];
                } else {
                    taup[i][k] = tables.noik[i][k] * (tables.toik[i][k] * lntau).exp();
                }
            }
        }
    }
}

/// The residual Helmholtz derivatives, indexed `ar[tau-order][delta-order]`.
///
/// `itau` computes the tau derivatives (`ar[1][..]`, `ar[2][0]`) and the third delta
/// derivative; the pressure-only call sets it false.
#[must_use]
pub fn alphar(itau: bool, t: f64, d: f64, x: &[f64], tables: &Tables) -> [[f64; 4]; 4] {
    let mut ar = [[0.0; 4]; 4];
    let (tr, dr) = reducing_parameters(x, tables);
    let del = d / dr;
    let tau = tr / t;
    let lntau = tau.ln();

    let mut delp = [0.0; 8];
    let mut expd = [0.0; 8];
    delp[1] = del;
    expd[1] = (-delp[1]).exp();
    for i in 2..=7 {
        delp[i] = delp[i - 1] * del;
        expd[i] = (-delp[i]).exp();
    }

    let mut taup = [[0.0; 25]; MAX_COMPONENTS + 1];
    t_terms(lntau, x, tables, &mut taup);

    // Pure-fluid contributions.
    for i in 1..=tables.ncomp {
        if x[i] <= EPSILON {
            continue;
        }
        for k in 1..=tables.kpol[i] as usize {
            let ndt = x[i] * delp[tables.doik[i][k] as usize] * taup[i][k];
            let ndtd = ndt * tables.doik[i][k] as f64;
            ar[0][1] += ndtd;
            ar[0][2] += ndtd * (tables.doik[i][k] - 1) as f64;
            if itau {
                let ndtt = ndt * tables.toik[i][k];
                ar[0][0] += ndt;
                ar[1][0] += ndtt;
                ar[2][0] += ndtt * (tables.toik[i][k] - 1.0);
                ar[1][1] += ndtt * tables.doik[i][k] as f64;
                ar[1][2] += ndtt * tables.doik[i][k] as f64 * (tables.doik[i][k] - 1) as f64;
                ar[0][3] += ndtd * (tables.doik[i][k] - 1) as f64 * (tables.doik[i][k] - 2) as f64;
            }
        }
        for k in (1 + tables.kpol[i]) as usize..=(tables.kpol[i] + tables.kexp[i]) as usize {
            let ndt = x[i]
                * delp[tables.doik[i][k] as usize]
                * taup[i][k]
                * expd[tables.coik[i][k] as usize];
            let ex = tables.coik[i][k] as f64 * delp[tables.coik[i][k] as usize];
            let ex2 = tables.doik[i][k] as f64 - ex;
            let ex3 = ex2 * (ex2 - 1.0);
            ar[0][1] += ndt * ex2;
            ar[0][2] += ndt * (ex3 - tables.coik[i][k] as f64 * ex);
            if itau {
                let ndtt = ndt * tables.toik[i][k];
                ar[0][0] += ndt;
                ar[1][0] += ndtt;
                ar[2][0] += ndtt * (tables.toik[i][k] - 1.0);
                ar[1][1] += ndtt * ex2;
                ar[1][2] += ndtt * (ex3 - tables.coik[i][k] as f64 * ex);
                ar[0][3] += ndt
                    * (ex3 * (ex2 - 2.0)
                        - ex * (3.0 * ex2 - 3.0 + tables.coik[i][k] as f64)
                            * tables.coik[i][k] as f64);
            }
        }
    }

    // Mixture departure contributions.
    let mut taupijk = [[0.0; 13]; 15];
    for i in 1..tables.ncomp {
        if x[i] <= EPSILON {
            continue;
        }
        for j in (i + 1)..=tables.ncomp {
            if x[j] <= EPSILON {
                continue;
            }
            let mn = tables.mnumb[i][j];
            if mn < 0 {
                continue;
            }
            let mn = mn as usize;
            let xijf = x[i] * x[j] * tables.fij[i][j];
            for k in 1..=tables.kpolij[mn] as usize {
                taupijk[mn][k] = tables.nijk[mn][k] * (tables.tijk[mn][k] * lntau).exp();
                let ndt = xijf * delp[tables.dijk[mn][k] as usize] * taupijk[mn][k];
                let ndtd = ndt * tables.dijk[mn][k] as f64;
                ar[0][1] += ndtd;
                ar[0][2] += ndtd * (tables.dijk[mn][k] - 1) as f64;
                if itau {
                    let ndtt = ndt * tables.tijk[mn][k];
                    ar[0][0] += ndt;
                    ar[1][0] += ndtt;
                    ar[2][0] += ndtt * (tables.tijk[mn][k] - 1.0);
                    ar[1][1] += ndtt * tables.dijk[mn][k] as f64;
                    ar[1][2] += ndtt * tables.dijk[mn][k] as f64 * (tables.dijk[mn][k] - 1) as f64;
                    ar[0][3] +=
                        ndtd * (tables.dijk[mn][k] - 1) as f64 * (tables.dijk[mn][k] - 2) as f64;
                }
            }
            for k in
                (1 + tables.kpolij[mn]) as usize..=(tables.kpolij[mn] + tables.kexpij[mn]) as usize
            {
                let cij0 = tables.cijk[mn][k] * delp[2];
                let eij0 = tables.eijk[mn][k] * del;
                let ndt = xijf
                    * tables.nijk[mn][k]
                    * delp[tables.dijk[mn][k] as usize]
                    * (cij0 + eij0 + tables.gijk[mn][k] + tables.tijk[mn][k] * lntau).exp();
                let ex = tables.dijk[mn][k] as f64 + 2.0 * cij0 + eij0;
                let ex2 = ex * ex - tables.dijk[mn][k] as f64 + 2.0 * cij0;
                ar[0][1] += ndt * ex;
                ar[0][2] += ndt * ex2;
                if itau {
                    let ndtt = ndt * tables.tijk[mn][k];
                    ar[0][0] += ndt;
                    ar[1][0] += ndtt;
                    ar[2][0] += ndtt * (tables.tijk[mn][k] - 1.0);
                    ar[1][1] += ndtt * ex;
                    ar[1][2] += ndtt * ex2;
                    ar[0][3] += ndt
                        * (ex * (ex2 - 2.0 * (tables.dijk[mn][k] as f64 - 2.0 * cij0))
                            + 2.0 * tables.dijk[mn][k] as f64);
                }
            }
        }
    }

    if let Some(gao) = tables.gao.as_deref() {
        crate::gerg2008_nh3::gao_terms(&mut ar, del, tau, x[gao.index], itau, gao);
    }
    if let Some(dep) = tables.nh3_dep.as_deref() {
        crate::gerg2008_nh3::nh3_departure(&mut ar, del, tau, x, itau, dep);
    }

    ar
}

/// The pressure (kPa) and its density derivative `dPdDsave` at `(T, D, x)`.
fn pressure(t: f64, d: f64, x: &[f64], tables: &Tables) -> (f64, f64) {
    let ar = alphar(false, t, d, x, tables);
    let z = 1.0 + ar[0][1];
    let p = d * R * t * z;
    let dpdd = R * t * (1.0 + 2.0 * ar[0][1] + ar[0][2]);
    (p, dpdd)
}

/// The molar mass of a composition, g/mol.
#[must_use]
pub fn molar_mass(x: &[f64], tables: &Tables) -> f64 {
    let mut mm = 0.0;
    for i in 1..=tables.ncomp {
        mm += x[i] * tables.mm[i];
    }
    mm
}

/// The full property set at a temperature (K), density (mol/L) and composition.
#[must_use]
pub fn properties(t: f64, d: f64, x: &[f64], tables: &Tables) -> Properties {
    let mm = molar_mass(x, tables);
    let a0 = alpha0(t, d, x, tables);
    let ar = alphar(true, t, d, x, tables);

    let rt = R * t;
    let z = 1.0 + ar[0][1];
    let pressure_kpa = d * rt * z;
    let dpdd = rt * (1.0 + 2.0 * ar[0][1] + ar[0][2]);
    let dpdt = d * R * (1.0 + ar[0][1] - ar[1][1]);
    let d2pdtd = R * (1.0 + 2.0 * ar[0][1] + ar[0][2] - 2.0 * ar[1][1] - ar[1][2]);

    let u = rt * (a0[1] + ar[1][0]);
    let h = rt * (1.0 + ar[0][1] + a0[1] + ar[1][0]);
    let s = R * (a0[1] + ar[1][0] - a0[0] - ar[0][0]);
    let cv = -R * (a0[2] + ar[2][0]);
    let g = rt * (1.0 + ar[0][1] + a0[0] + ar[0][0]);

    let (cp, d2pdd2, jt) = if d > EPSILON {
        let cp = cv + t * (dpdt / d) * (dpdt / d) / dpdd;
        let d2pdd2 = rt * (2.0 * ar[0][1] + 4.0 * ar[0][2] + ar[0][3]) / d;
        let jt = (t / d * dpdt / dpdd - 1.0) / cp / d;
        (cp, d2pdd2, jt)
    } else {
        (cv + R, 0.0, 1.0e20)
    };

    let w = if cv > EPSILON {
        (1000.0 * cp / cv * dpdd / mm).max(0.0).sqrt()
    } else {
        0.0
    };
    let kappa = w * w * mm / (rt * 1000.0 * z);

    Properties {
        pressure_kpa,
        z,
        dpdd,
        d2pdd2,
        dpdt,
        d2pdtd,
        jt,
        kappa,
        u,
        h,
        s,
        cv,
        cp,
        g,
        w,
    }
}

/// Solve `P(D) = pressure_kpa` for the molar density (mol/L) by Newton iteration in
/// `log(1/D)`, with the GERG-2008 restart strategy.
#[must_use]
pub fn solve_density(t: f64, pressure_kpa: f64, x: &[f64], tables: &Tables) -> f64 {
    let (tcx, dcx) = pseudo_critical_point(x, tables);
    let mut d = pressure_kpa / R / t;
    let plog = pressure_kpa.ln();
    let mut vlog = -d.ln();
    let tolr = 1e-7;
    let mut n_fail = 0;
    let mut i_fail = 0;

    for it in 1..=50 {
        if !(-7.0..=100.0).contains(&vlog) || matches!(it, 20 | 30 | 40) || i_fail == 1 {
            i_fail = 0;
            if n_fail > 2 {
                return pressure_kpa / R / t;
            }
            n_fail += 1;
            d = match n_fail {
                1 => dcx * 3.0,
                2 => dcx * 2.5,
                _ => dcx * 2.0,
            };
            vlog = -d.ln();
        }
        d = (-vlog).exp();
        let (p2, dpdd) = pressure(t, d, x, tables);
        if dpdd < EPSILON || p2 < EPSILON {
            let mut vinc = if d > dcx { -0.1 } else { 0.1 };
            if it > 5 {
                vinc /= 2.0;
            }
            if it > 10 && it < 20 {
                vinc /= 5.0;
            }
            vlog += vinc;
        } else {
            let dpdlv = -d * dpdd;
            let vdiff = (p2.ln() - plog) * p2 / dpdlv;
            vlog += -vdiff;
            if vdiff.abs() < tolr {
                if dpdd < 0.0 {
                    i_fail = 1;
                } else {
                    let _ = tcx;
                    return (-vlog).exp();
                }
            }
        }
    }
    pressure_kpa / R / t
}

/// The dimensionless residual Helmholtz energy `alpha^r` at `(T, D, x)`, NeqSim's
/// `GERG2008.residualEnergy`.
#[must_use]
pub fn residual_energy(t: f64, d: f64, x: &[f64], tables: &Tables) -> f64 {
    alphar(true, t, d, x, tables)[0][0]
}

/// The molar density (mol/L) at `(T, p)` by `DensityGERG`'s log-volume Newton iteration.
///
/// `flag == 2` seeds the liquid region; `flag > 0` also applies the two-phase stability
/// checks and returns the ideal-gas density when they fail.
#[must_use]
pub fn density_gerg(flag: i32, t: f64, p_kpa: f64, x: &[f64], tables: &Tables) -> f64 {
    if p_kpa < EPSILON {
        return 0.0;
    }
    let (_, dcx) = pseudo_critical_point(x, tables);
    let mut d = if flag == 2 { dcx * 3.0 } else { p_kpa / R / t };
    let plog = p_kpa.ln();
    let mut vlog = -d.ln();
    let mut n_fail = 0;
    let mut i_fail = 0;

    for it in 1..=50 {
        if !(-7.0..=100.0).contains(&vlog) || matches!(it, 20 | 30 | 40) || i_fail == 1 {
            i_fail = 0;
            if n_fail > 2 {
                d = p_kpa / R / t;
            }
            n_fail += 1;
            if n_fail == 1 {
                d = dcx * 3.0;
            } else if n_fail == 2 {
                d = dcx * 2.5;
            } else if n_fail == 3 {
                d = dcx * 2.0;
            }
            vlog = -d.ln();
        }
        d = (-vlog).exp();
        let (p2, dpdd) = pressure(t, d, x, tables);
        if dpdd < EPSILON || p2 < EPSILON {
            let mut vinc = if d > dcx { -0.1 } else { 0.1 };
            if it > 5 {
                vinc /= 2.0;
            }
            if it > 10 && it < 20 {
                vinc /= 5.0;
            }
            vlog += vinc;
        } else {
            let dpdlv = -d * dpdd;
            let vdiff = (p2.ln() - plog) * p2 / dpdlv;
            vlog += -vdiff;
            if vdiff.abs() < 1e-7 {
                if dpdd < 0.0 {
                    i_fail = 1;
                } else {
                    d = (-vlog).exp();
                    if flag > 0 {
                        let props = properties(t, d, x, tables);
                        if props.pressure_kpa <= 0.0
                            || props.dpdd <= 0.0
                            || props.d2pdtd <= 0.0
                            || props.cv <= 0.0
                            || props.cp <= 0.0
                            || props.w <= 0.0
                        {
                            return p_kpa / R / t;
                        }
                    }
                    return d;
                }
            }
        }
    }
    p_kpa / R / t
}

/// The density root `GERG2008.phaseDensity` selects, mol/L.
///
/// `liquid` asks for the high-density branch (flag 2): the reference-EOS liquid solver
/// first, then `density_gerg` as the fallback, and `None` when neither gives a
/// mechanically stable pressure-closed root. A gas request (flag 0) that fails the same
/// check falls back to the liquid branch, as the class does.
#[must_use]
pub fn phase_density(liquid: bool, t: f64, p_kpa: f64, x: &[f64], tables: &Tables) -> Option<f64> {
    if !(t > 0.0 && t.is_finite() && p_kpa > 0.0 && p_kpa.is_finite()) {
        return None;
    }
    let flag = if liquid { 2 } else { 0 };
    let mut density = f64::NAN;
    if flag == 2 {
        let last_slope = Cell::new(0.0);
        let pressure_at = |d: f64| {
            let (p, dpdd) = pressure(t, d, x, tables);
            last_slope.set(dpdd);
            p
        };
        let slope_at = || last_slope.get();
        density =
            crate::reference_eos_liquid_density::solve_with_slope(p_kpa, pressure_at, slope_at);
    }
    if density <= 0.0 || !density.is_finite() {
        density = density_gerg(flag, t, p_kpa, x, tables);
        let (p_calc, dpdd) = pressure(t, density, x, tables);
        if !(density > 0.0 && dpdd > 0.0 && (p_calc - p_kpa).abs() <= 1e-7 * p_kpa) {
            if flag == 2 {
                return None;
            }
            return phase_density(true, t, p_kpa, x, tables);
        }
    }
    Some(density)
}

/// The pseudo-critical temperature and density, mole-fraction averages.
fn pseudo_critical_point(x: &[f64], tables: &Tables) -> (f64, f64) {
    let mut tcx = 0.0;
    let mut vcx = 0.0;
    for i in 1..=tables.ncomp {
        tcx += x[i] * tables.tc[i];
        vcx += x[i] / tables.dc[i];
    }
    let dcx = if vcx > EPSILON { 1.0 / vcx } else { 0.0 };
    (tcx, dcx)
}
