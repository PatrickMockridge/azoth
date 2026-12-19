//! SAFT-VR-Mie's association contribution.
//!
//! `PhaseSAFTVRMie` and `ComponentSAFTVRMie`: the Dufal association integral, the
//! site schemes, the site-fraction solve, and the Helmholtz energy's density,
//! composition and temperature derivatives.

use azoth_core::{AzothError, Result};

use crate::association::R;
use crate::pcsaft::AVOGADRO;
use crate::saft_vr_mie::MieComponent;

/// Dufal et al. (2015), Table A-1. Row is the power of reduced density, column the
/// power of reduced temperature.
const DUFAL_C: [[f64; 11]; 11] = [
    [
        0.0756425183020431,
        -0.128667137050961,
        0.128350632316055,
        -0.0725321780970292,
        0.0257782547511452,
        -0.00601170055221687,
        0.000933363147191978,
        -9.55607377143667e-05,
        6.19576039900837e-06,
        -2.30466608213628e-07,
        3.74605718435540e-09,
    ],
    [
        0.134228218276565,
        -0.182682168504886,
        0.0771662412959262,
        -0.000717458641164565,
        -0.00872427344283170,
        0.00297971836051287,
        -0.000484863997651451,
        4.35262491516424e-05,
        -2.07789181640066e-06,
        4.13749349344802e-08,
        0.0,
    ],
    [
        -0.565116428942893,
        1.00930692226792,
        -0.660166945915607,
        0.214492212294301,
        -0.0388462990166792,
        0.00406016982985030,
        -0.000239515566373142,
        7.25488368831468e-06,
        -8.58904640281928e-08,
        0.0,
        0.0,
    ],
    [
        -0.387336382687019,
        -0.211614570109503,
        0.450442894490509,
        -0.176931752538907,
        0.0317171522104923,
        -0.00291368915845693,
        0.000130193710011706,
        -2.14505500786531e-06,
        0.0,
        0.0,
        0.0,
    ],
    [
        2.13713180911797,
        -2.02798460133021,
        0.336709255682693,
        0.00118106507393722,
        -0.00600058423301506,
        0.000626343952584415,
        -2.03636395699819e-05,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        -0.300527494795524,
        2.89920714512243,
        -0.567134839686498,
        0.0518085125423494,
        -0.00239326776760414,
        4.15107362643844e-05,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        -6.21028065719194,
        -1.92883360342573,
        0.284109761066570,
        -0.0157606767372364,
        0.000368599073256615,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        11.6083532818029,
        0.742215544511197,
        -0.0823976531246117,
        0.00186167650098254,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        -10.2632535542427,
        -0.125035689035085,
        0.0114299144831867,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        4.65297446837297,
        -0.00192518067137033,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        -0.867296219639940,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
];

/// The Dufal association integral `I(T*, rho*)`.
#[must_use]
pub fn dufal_integral(tr: f64, rho_star: f64) -> f64 {
    let mut result = 0.0;
    let mut rho_n = 1.0;
    for (n, row) in DUFAL_C.iter().enumerate() {
        let mut sum_m = 0.0;
        let mut tr_m = 1.0;
        for coefficient in row.iter().take(11 - n) {
            sum_m += coefficient * tr_m;
            tr_m *= tr;
        }
        result += sum_m * rho_n;
        rho_n *= rho_star;
    }
    result
}

/// `dI/d rho*`.
#[must_use]
pub fn dufal_integral_d_rho_star(tr: f64, rho_star: f64) -> f64 {
    let mut result = 0.0;
    let mut rho_nm1 = 1.0;
    for (n, row) in DUFAL_C.iter().enumerate().skip(1) {
        let mut sum_m = 0.0;
        let mut tr_m = 1.0;
        for coefficient in row.iter().take(11 - n) {
            sum_m += coefficient * tr_m;
            tr_m *= tr;
        }
        result += n as f64 * sum_m * rho_nm1;
        rho_nm1 *= rho_star;
    }
    result
}

/// `dI/dT*`.
#[must_use]
pub fn dufal_integral_d_tr(tr: f64, rho_star: f64) -> f64 {
    let mut result = 0.0;
    let mut rho_n = 1.0;
    for (n, row) in DUFAL_C.iter().enumerate() {
        let mut sum_m = 0.0;
        let mut tr_m = 1.0;
        for (m, coefficient) in row.iter().enumerate().take(11 - n).skip(1) {
            sum_m += m as f64 * coefficient * tr_m;
            tr_m *= tr;
        }
        result += sum_m * rho_n;
        rho_n *= rho_star;
    }
    result
}

/// The site scheme a component name denotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MieSiteScheme {
    /// No scheme.
    None,
    /// One site, bonded to itself.
    OneA,
    /// Two equivalent sites, bonded to themselves and each other.
    TwoA,
    /// Two sites, donor then acceptor.
    TwoB,
    /// Two donors and one acceptor.
    ThreeB,
    /// Two donors and two acceptors.
    FourC,
}

impl MieSiteScheme {
    /// Parse the table's scheme name.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.trim() {
            "1A" => Self::OneA,
            "2A" => Self::TwoA,
            "2B" => Self::TwoB,
            "3B" => Self::ThreeB,
            "4C" => Self::FourC,
            _ => Self::None,
        }
    }

    fn is_donor(self, sites: usize, site: usize) -> bool {
        match self {
            Self::OneA if sites >= 1 => site == 0,
            Self::TwoA if sites >= 2 => site < 2,
            Self::TwoB if sites >= 2 => site == 0,
            Self::ThreeB if sites >= 3 => site < 2,
            Self::FourC if sites >= 4 => site < 2,
            _ => false,
        }
    }

    fn is_acceptor(self, sites: usize, site: usize) -> bool {
        match self {
            Self::OneA if sites >= 1 => site == 0,
            Self::TwoA if sites >= 2 => site < 2,
            Self::TwoB if sites >= 2 => site == 1,
            Self::ThreeB if sites >= 3 => site == 2,
            Self::FourC if sites >= 4 => (2..4).contains(&site),
            _ => false,
        }
    }
}

/// One component's association parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MieAssociationComponent {
    /// Sites the component carries.
    pub sites: usize,
    /// The component's scheme.
    pub scheme: MieSiteScheme,
    /// Effective association energy over `R`, in K, after the PCSAFT fallback.
    pub energy: f64,
    /// SAFT-VR-Mie bond volume, in m^3.
    pub volume: f64,
    /// Whether the class counts this component as associating.
    pub active: bool,
}

impl MieAssociationComponent {
    /// Resolve one component the way `ComponentSAFTVRMie` and `PhaseSAFTVRMie` do.
    ///
    /// `active` is the source's `hasAssociationParams` test; the energy is the VR value
    /// when positive and the PCSAFT value otherwise, while the strength always uses the
    /// VR volume without that fallback.
    #[must_use]
    pub fn from_databank(
        sites: usize,
        scheme: MieSiteScheme,
        sigma: f64,
        pcsaft_energy: f64,
        pcsaft_volume: f64,
        vrmie_energy: f64,
        vrmie_volume: f64,
    ) -> Self {
        let energy = if vrmie_energy > 0.0 {
            vrmie_energy
        } else {
            pcsaft_energy
        };
        let active = sites > 0
            && energy != 0.0
            && (vrmie_volume > 0.0 || pcsaft_volume != 0.0)
            && sigma > 0.0;
        Self {
            sites,
            scheme,
            energy,
            volume: vrmie_volume,
            active,
        }
    }
}

/// The association contribution at one state.
#[derive(Debug, Clone, PartialEq)]
pub struct MieAssociationState {
    /// Whether any component is associating.
    pub use_association: bool,
    /// Site fractions in component order.
    pub site_fractions: Vec<f64>,
    /// `sum_i sum_A (1 - X_Ai)`, per mole.
    pub unbonded_sites: f64,
    /// `A_assoc/(R T)`, per mole.
    pub helmholtz_rt: f64,
    /// `d(A_assoc/(R T))/dV`.
    pub d_helmholtz_dv: f64,
    /// `d(A_assoc/(R T))/dn_i` at fixed `T` and `V`.
    pub d_helmholtz_dn: Vec<f64>,
}

impl MieAssociationState {
    fn zero(components: usize, use_association: bool) -> Self {
        Self {
            use_association,
            site_fractions: Vec::new(),
            unbonded_sites: 0.0,
            helmholtz_rt: 0.0,
            d_helmholtz_dv: 0.0,
            d_helmholtz_dn: vec![0.0; components],
        }
    }
}

/// A mixture's association parameters and site offsets.
#[derive(Debug, Clone, PartialEq)]
pub struct MieAssociation {
    components: Vec<MieAssociationComponent>,
    offsets: Vec<usize>,
}

impl MieAssociation {
    /// Build the association structure.
    #[must_use]
    pub fn new(components: Vec<MieAssociationComponent>) -> Self {
        let mut offsets = Vec::with_capacity(components.len() + 1);
        let mut total = 0;
        for component in &components {
            offsets.push(total);
            if component.active {
                total += component.sites;
            }
        }
        offsets.push(total);
        Self {
            components,
            offsets,
        }
    }

    /// No associating components.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            components: Vec::new(),
            offsets: vec![0],
        }
    }

    /// Whether any component carries active association sites.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.total_sites() > 0
    }

    /// The number of association sites in the phase.
    #[must_use]
    pub fn total_sites(&self) -> usize {
        *self.offsets.last().unwrap_or(&0)
    }

    /// The sites belonging to component `i`.
    fn sites_of(&self, i: usize) -> std::ops::Range<usize> {
        self.offsets[i]..self.offsets[i + 1]
    }

    fn component_of_site(&self, site: usize) -> usize {
        self.offsets.partition_point(|&offset| offset <= site) - 1
    }

    fn self_bonds(&self, i: usize, a: usize, b: usize) -> bool {
        if !self.components[i].active {
            return false;
        }
        let scheme = self.components[i].scheme;
        let sites = self.components[i].sites;
        (scheme.is_donor(sites, a) && scheme.is_acceptor(sites, b))
            || (scheme.is_acceptor(sites, a) && scheme.is_donor(sites, b))
    }

    fn cross_bonds(&self, i: usize, a: usize, j: usize, b: usize) -> bool {
        if !self.components[i].active || !self.components[j].active {
            return false;
        }
        let si = self.components[i];
        let sj = self.components[j];
        (si.scheme.is_donor(si.sites, a) && sj.scheme.is_acceptor(sj.sites, b))
            || (si.scheme.is_acceptor(si.sites, a) && sj.scheme.is_donor(sj.sites, b))
    }

    fn bonds(&self, a: usize, b: usize) -> bool {
        let (ia, ib) = (self.component_of_site(a), self.component_of_site(b));
        let (sa, sb) = (a - self.offsets[ia], b - self.offsets[ib]);
        if ia == ib {
            self.self_bonds(ia, sa, sb)
        } else {
            self.cross_bonds(ia, sa, ib, sb)
        }
    }

    fn reduced_density(components: &[MieComponent], x: &[f64], v: f64) -> (f64, f64, f64) {
        let total_segments: f64 = components
            .iter()
            .zip(x)
            .map(|(component, xi)| xi * component.m)
            .sum();
        let mut sigma3 = 0.0;
        for (component, xi) in components.iter().zip(x) {
            let segments = xi * component.m;
            sigma3 += segments * segments * component.sigma.powi(3);
        }
        if total_segments > 0.0 {
            sigma3 /= total_segments * total_segments;
        }
        let rho_segments = AVOGADRO * total_segments / v;
        (rho_segments * sigma3, total_segments, sigma3)
    }

    fn reference_temperature(&self, components: &[MieComponent]) -> f64 {
        for (i, mie) in components.iter().enumerate() {
            if self.components[i].active {
                return mie.epsik;
            }
        }
        1.0
    }

    fn delta_matrix(&self, components: &[MieComponent], t: f64, rho_star: f64) -> Vec<f64> {
        let sites = self.total_sites();
        let mut delta = vec![0.0; sites * sites];
        for a in 0..sites {
            let ia = self.component_of_site(a);
            for b in 0..sites {
                if !self.bonds(a, b) {
                    continue;
                }
                let ib = self.component_of_site(b);
                let ci = self.components[ia];
                let cj = self.components[ib];
                let energy = 0.5 * (ci.energy + cj.energy);
                let volume = (ci.volume.abs() * cj.volume.abs()).sqrt();
                let eps_dispersion = (components[ia].epsik * components[ib].epsik).sqrt();
                let tr = t / eps_dispersion;
                let integral = dufal_integral(tr, rho_star);
                let exp_term = (energy / (R * t)).exp() - 1.0;
                delta[a * sites + b] = exp_term * AVOGADRO * volume * integral;
            }
        }
        delta
    }

    fn solve_from(
        &self,
        components: &[MieComponent],
        x: &[f64],
        t: f64,
        v: f64,
        initial: Option<&[f64]>,
    ) -> Result<MieAssociationState> {
        if self.total_sites() == 0 {
            return Ok(MieAssociationState::zero(components.len(), false));
        }
        if !t.is_finite() || t <= 0.0 || !v.is_finite() || v <= 0.0 {
            return Err(AzothError::OutOfRange {
                field: "T".to_string(),
                value: if t <= 0.0 { t } else { v },
                detail: "the association solve needs a positive temperature and volume".to_string(),
            });
        }

        let (rho_star, _, _) = Self::reduced_density(components, x, v);
        let eps_ref = self.reference_temperature(components);
        let tr_ref = t / eps_ref;
        let integral_ref = dufal_integral(tr_ref, rho_star);
        let d_integral = dufal_integral_d_rho_star(tr_ref, rho_star);
        let gcpav = if integral_ref > 1.0e-30 {
            -rho_star / (v * integral_ref) * d_integral
        } else {
            0.0
        };

        let sites = self.total_sites();
        let delta = self.delta_matrix(components, t, rho_star);
        let mut fractions = initial
            .filter(|guess| guess.len() == sites)
            .map_or_else(|| vec![1.0; sites], <[f64]>::to_vec);

        for _ in 0..500 {
            let mut max_change: f64 = 0.0;
            for i in 0..components.len() {
                for a in self.sites_of(i) {
                    let mut sum = 0.0;
                    for (j, &xj) in x.iter().enumerate() {
                        for b in self.sites_of(j) {
                            sum += xj / v * delta[a * sites + b] * fractions[b];
                        }
                    }
                    let new = 1.0 / (1.0 + sum);
                    max_change = max_change.max((new - fractions[a]).abs());
                    fractions[a] = new;
                }
            }
            if max_change < 1.0e-14 {
                break;
            }
        }

        let unbonded_sites: f64 = (0..components.len())
            .map(|i| {
                let per_site: f64 = self.sites_of(i).map(|a| 1.0 - fractions[a]).sum();
                x[i] * per_site
            })
            .sum();
        let helmholtz_rt: f64 = (0..components.len())
            .map(|i| {
                let per_site: f64 = self
                    .sites_of(i)
                    .map(|a| fractions[a].ln() - fractions[a] / 2.0 + 0.5)
                    .sum();
                x[i] * per_site
            })
            .sum();
        let d_helmholtz_dv = 0.5 / v * (1.0 - v * gcpav) * unbonded_sites;

        let mut d_helmholtz_dn = vec![0.0; components.len()];
        for i in 0..components.len() {
            let site_range = self.sites_of(i);
            if site_range.is_empty() {
                continue;
            }
            let sum_ln: f64 = site_range.map(|a| fractions[a].ln()).sum();
            let d_rho_star = AVOGADRO * components[i].m * components[i].sigma.powi(3) / v;
            let d_ln_integral = if integral_ref > 1.0e-30 {
                d_integral / integral_ref * d_rho_star
            } else {
                0.0
            };
            d_helmholtz_dn[i] = sum_ln - 0.5 * unbonded_sites * d_ln_integral;
        }

        Ok(MieAssociationState {
            use_association: true,
            site_fractions: fractions,
            unbonded_sites,
            helmholtz_rt,
            d_helmholtz_dv,
            d_helmholtz_dn,
        })
    }

    /// Solve the association state at a temperature, molar volume and composition.
    ///
    /// # Errors
    /// * [`AzothError::OutOfRange`] if the temperature or volume is not positive.
    pub fn solve(
        &self,
        components: &[MieComponent],
        x: &[f64],
        t: f64,
        v: f64,
    ) -> Result<MieAssociationState> {
        self.solve_from(components, x, t, v, None)
    }

    /// `T d(A_assoc/(R T))/dT` at fixed volume, with the sites re-solved at each
    /// perturbed temperature.
    ///
    /// NeqSim's `updateAssociationTemperatureDerivatives` uses a step of `2e-4 T`.
    ///
    /// # Errors
    /// As [`Self::solve`].
    pub fn t_d_helmholtz_dt(
        &self,
        components: &[MieComponent],
        x: &[f64],
        t: f64,
        v: f64,
        state: &MieAssociationState,
    ) -> Result<f64> {
        if !state.use_association {
            return Ok(0.0);
        }
        let step = t * 2.0e-4;
        let plus = self.solve_from(components, x, t + step, v, Some(&state.site_fractions))?;
        let minus = self.solve_from(components, x, t - step, v, Some(&state.site_fractions))?;
        Ok(t * (plus.helmholtz_rt - minus.helmholtz_rt) / (2.0 * step))
    }
}
