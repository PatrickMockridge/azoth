//! The GERG-2008 ammonia extension's coefficient tables, as NeqSim's `GERG2008NH3`
//! leaves them after `SetupGERG()`.
//!
//! `SetupGERG()` calls the parent's setup at 21 components and then adds ammonia as
//! component 22: its pure-fluid and ideal-gas entry, its binary reducing parameters after
//! `recalculateAmmoniaParameters()`'s transform, the Gao et al. (2020) reference-equation
//! arrays, and the two GBS departure pairs. The values here are that post-setup state, read
//! from `validation/neqsim/captures/gerg2008_nh3_probe.tsv`; the raw assignments are not
//! re-derived.

// The coefficients carry the capture's `%.17g` spelling; its trailing digits are the same
// double, not extra precision.
#![allow(clippy::excessive_precision)]

use std::sync::OnceLock;

use crate::gerg2008::{Tables, base_tables};

/// The Gao et al. (2020) 20-term pure-ammonia residual's coefficients.
#[derive(Clone, Copy)]
pub struct GaoRules {
    /// The component index the term is weighted by, NeqSim's `NH3_IDX`.
    pub index: usize,
    /// The eight power terms' amplitudes.
    pub pow_n: [f64; 8],
    /// The eight power terms' density exponents.
    pub pow_d: [i32; 8],
    /// The eight power terms' temperature exponents.
    pub pow_t: [f64; 8],
    /// The eight power terms' exponential density exponents, `0` for the polynomial five.
    pub pow_l: [i32; 8],
    /// The ten Gaussian terms' amplitudes.
    pub gauss_n: [f64; 10],
    /// The ten Gaussian terms' density exponents.
    pub gauss_d: [i32; 10],
    /// The ten Gaussian terms' temperature exponents.
    pub gauss_t: [f64; 10],
    /// The ten Gaussian terms' `eta` widths.
    pub gauss_eta: [f64; 10],
    /// The ten Gaussian terms' `beta` widths.
    pub gauss_beta: [f64; 10],
    /// The ten Gaussian terms' `gamma` centres.
    pub gauss_gamma: [f64; 10],
    /// The ten Gaussian terms' `epsilon` centres.
    pub gauss_eps: [f64; 10],
    /// The two GaoB terms' amplitudes.
    pub b_n: [f64; 2],
    /// The two GaoB terms' density exponents.
    pub b_d: [i32; 2],
    /// The two GaoB terms' temperature exponents.
    pub b_t: [f64; 2],
    /// The two GaoB terms' `eta` widths.
    pub b_eta: [f64; 2],
    /// The two GaoB terms' `beta` widths.
    pub b_beta: [f64; 2],
    /// The two GaoB terms' `gamma` centres.
    pub b_gamma: [f64; 2],
    /// The two GaoB terms' `epsilon` centres.
    pub b_eps: [f64; 2],
    /// The two GaoB terms' `b` offsets.
    pub b_b: [f64; 2],
}

/// One GBS departure pair: polynomial and quadratic tau-Gaussian terms.
#[derive(Clone, Copy)]
pub struct Nh3DeparturePair {
    /// The other component's index, NeqSim's `nh3DepI`.
    pub lower: usize,
    /// The departure factor, NeqSim's `nh3DepFij`.
    pub fij: f64,
    /// The number of polynomial terms.
    pub kpol: usize,
    /// The polynomial amplitudes.
    pub pol_n: [f64; 2],
    /// The polynomial density exponents.
    pub pol_d: [f64; 2],
    /// The polynomial temperature exponents.
    pub pol_t: [f64; 2],
    /// The number of GBS terms.
    pub kgbs: usize,
    /// The GBS amplitudes.
    pub gbs_n: [f64; 2],
    /// The GBS density exponents.
    pub gbs_d: [f64; 2],
    /// The GBS temperature exponents.
    pub gbs_t: [f64; 2],
    /// The GBS `eta` widths.
    pub gbs_eta: [f64; 2],
    /// The GBS `epsilon` centres.
    pub gbs_eps: [f64; 2],
    /// The GBS `beta` widths.
    pub gbs_beta: [f64; 2],
    /// The GBS `gamma` centres.
    pub gbs_gamma: [f64; 2],
}

/// The ammonia departure block, which the class keeps outside the parent's model arrays.
#[derive(Clone, Copy)]
pub struct Nh3Departure {
    /// The ammonia component index, NeqSim's `NH3_IDX`.
    pub nh3_index: usize,
    /// The two pairs, NeqSim's `nh3DepI`.
    pub pairs: [Nh3DeparturePair; 2],
}

const GAO: GaoRules = GaoRules {
    index: 22,
    pow_n: [
        0.0061322320000000000,
        1.7395866000000000,
        -2.2261792000000000,
        -0.30127553000000000,
        0.089670230000000000,
        -0.076387037000000000,
        -0.84063963000000000,
        -0.27026327000000000,
    ],
    pow_d: [4, 1, 1, 2, 3, 3, 2, 3],
    pow_t: [
        1.0000000000000000,
        0.38200000000000000,
        1.0000000000000000,
        1.0000000000000000,
        0.67700000000000000,
        2.9150000000000000,
        3.5100000000000000,
        1.0630000000000000,
    ],
    pow_l: [0, 0, 0, 0, 0, 2, 2, 1],
    gauss_n: [
        6.2125780000000000,
        -5.7844357000000000,
        2.4817542000000000,
        -2.3739168000000000,
        0.014936970000000000,
        -3.7749264000000000,
        0.00062543480000000000,
        -1.7359000000000000e-05,
        -0.13462033000000000,
        0.077490728390000000,
    ],
    gauss_d: [1, 1, 1, 2, 2, 1, 3, 3, 1, 1],
    gauss_t: [
        0.65500000000000000,
        1.3000000000000000,
        3.1000000000000000,
        1.4395000000000000,
        1.6230000000000000,
        0.64300000000000000,
        1.1300000000000000,
        4.5000000000000000,
        1.0000000000000000,
        4.0000000000000000,
    ],
    gauss_eta: [
        0.42776000000000000,
        0.64240000000000000,
        0.81750000000000000,
        0.79950000000000000,
        0.91000000000000000,
        0.35740000000000000,
        1.2100000000000000,
        4.1400000000000000,
        22.560000000000000,
        22.680000000000000,
    ],
    gauss_beta: [
        1.7080000000000000,
        1.4865000000000000,
        2.0915000000000000,
        2.4300000000000000,
        0.48800000000000000,
        1.1000000000000000,
        0.85000000000000000,
        1.1400000000000000,
        945.64000000000000,
        993.85000000000000,
    ],
    gauss_gamma: [
        1.0360000000000000,
        1.2777000000000000,
        1.0830000000000000,
        1.2906000000000000,
        0.92800000000000000,
        0.93400000000000000,
        0.91900000000000000,
        1.8520000000000000,
        1.0589700000000000,
        1.0527700000000000,
    ],
    gauss_eps: [
        -0.072600000000000000,
        -0.12740000000000000,
        0.75270000000000000,
        0.57000000000000000,
        2.2000000000000000,
        -0.24300000000000000,
        2.9600000000000000,
        3.0200000000000000,
        0.95740000000000000,
        0.95760000000000000,
    ],
    b_n: [-1.6909858000000000, 0.93739074000000000],
    b_d: [1, 1],
    b_t: [4.3315000000000000, 4.0150000000000000],
    b_eta: [-2.8452000000000000, -2.8342000000000000],
    b_beta: [0.36960000000000000, 0.29620000000000000],
    b_gamma: [1.1080000000000000, 1.3130000000000000],
    b_eps: [0.44780000000000000, 0.44689000000000000],
    b_b: [1.2440000000000000, 0.68260000000000000],
};

const NH3_DEP: Nh3Departure = Nh3Departure {
    nh3_index: 22,
    pairs: [
        Nh3DeparturePair {
            lower: 21,
            fij: 1.0000000000000000,
            kpol: 1,
            pol_n: [0.023507850000000000, 0.0],
            pol_d: [2.3000000000000000, 0.0],
            pol_t: [3.0000000000000000, 0.0],
            kgbs: 2,
            gbs_n: [-1.9137760000000000, 1.6240620000000000],
            gbs_d: [1.6500000000000000, 0.42000000000000000],
            gbs_t: [1.0000000000000000, 1.0000000000000000],
            gbs_eta: [1.3000000000000000, 1.5000000000000000],
            gbs_eps: [0.60000000000000000, 0.50000000000000000],
            gbs_beta: [0.90000000000000000, 1.5000000000000000],
            gbs_gamma: [0.31000000000000000, 0.39000000000000000],
        },
        Nh3DeparturePair {
            lower: 15,
            fij: 1.0000000000000000,
            kpol: 2,
            pol_n: [-3.7355800000000000, -7.4709200000000000],
            pol_d: [1.2800000000000000, 2.0500000000000000],
            pol_t: [1.0000000000000000, 2.0000000000000000],
            kgbs: 2,
            gbs_n: [1.9841300000000000, 1.8719100000000000],
            gbs_d: [2.6000000000000000, 3.1300000000000000],
            gbs_t: [1.0000000000000000, 2.0000000000000000],
            gbs_eta: [0.61000000000000000, 1.6000000000000000],
            gbs_eps: [2.0600000000000000, 1.7400000000000000],
            gbs_beta: [0.79000000000000000, 2.1000000000000000],
            gbs_gamma: [0.80000000000000000, 1.6200000000000000],
        },
    ],
};

/// The `bvij[i][22]` values for `i = 1..=22`, post-transform.
const PAIR_BV: [f64; 22] = [
    1.0452424616409999,
    1.1183316301440000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    0.97661829760000000,
    1.0000000000000000,
    1.1183316301440000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.3140632982759999,
    1.0000000000000000,
];
/// The `gvij[i][22]` values for `i = 1..=22`, post-transform.
const PAIR_GV: [f64; 22] = [
    0.081873241908504290,
    0.081544199111821560,
    0.083119944676560380,
    0.10514522444504203,
    0.12603881647434073,
    0.14696354858394930,
    0.14560500820206473,
    0.16260111559395912,
    0.16432683494125558,
    0.18304976426759903,
    0.20218853249171950,
    0.21835053212567707,
    0.23747255729960023,
    0.25360021541201200,
    0.077856839432739690,
    0.081868575729399040,
    0.082834953934190460,
    0.064102924166218160,
    0.084956695984132410,
    0.064934727199174670,
    0.084456064197066570,
    0.073014018691588790,
];
/// The `btij[i][22]` values for `i = 1..=22`, post-transform.
const PAIR_BT: [f64; 22] = [
    1.0121526993639998,
    0.54750676396899990,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    1.0207060900000000,
    1.0000000000000000,
    0.54750676396899990,
    1.0000000000000000,
    1.0000000000000000,
    1.0000000000000000,
    0.57233158867600010,
    1.0000000000000000,
];
/// The `gtij[i][22]` values for `i = 1..=22`, post-transform.
const PAIR_GT: [f64; 22] = [
    299.21778388735760,
    242.26187408410794,
    351.20112868839130,
    351.88974170896200,
    387.28055334602070,
    406.68693428729665,
    415.22728113648800,
    432.08742865304470,
    436.45335604162790,
    453.81877352088463,
    468.03324967356750,
    480.51370344663430,
    491.04551520200243,
    500.51414765219175,
    85.543180913751400,
    250.39528547966628,
    293.19256085312390,
    512.28532456044450,
    388.99156289050790,
    45.902133588755970,
    194.70951643690960,
    405.56000000000000,
];

/// The 22-component table set, `GERG2008NH3.SetupGERG()`'s post-setup state.
#[must_use]
pub fn nh3_tables() -> &'static Tables {
    static NH3: OnceLock<Tables> = OnceLock::new();
    NH3.get_or_init(|| {
        let mut tables = base_tables().clone();
        tables.ncomp = 22;
        tables.mm[22] = 17.030520000000000;
        tables.dc[22] = 13.696000000000000;
        tables.tc[22] = 405.56000000000000;
        tables.kpol[22] = 0;
        tables.kexp[22] = 0;
        tables.n0i[22] = [
            0.0,
            25.199541711522816,
            -5946.6258153614570,
            3.0000137110330036,
            2.2240101644458004,
            3.1480143874439652,
            0.95790437793283800,
            0.0000000000000000,
        ];
        tables.th0i[22][4] = 1646.0000000000000;
        tables.th0i[22][5] = 3965.0000000000000;
        tables.th0i[22][6] = 7231.0000000000000;
        tables.th0i[22][7] = 0.0000000000000000;
        for i in 0..22 {
            tables.bvij[i + 1][22] = PAIR_BV[i];
            tables.gvij[i + 1][22] = PAIR_GV[i];
            tables.btij[i + 1][22] = PAIR_BT[i];
            tables.gtij[i + 1][22] = PAIR_GT[i];
        }
        tables.gao = Some(Box::new(GAO));
        tables.nh3_dep = Some(Box::new(NH3_DEP));
        tables
    })
}
