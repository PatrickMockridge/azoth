//! Associating PC-SAFT's association layer.
//!
//! `PhasePCSAFTa` adds the Wertheim association term to [`crate::pcsaft`]. Its site
//! fractions solve the same mass-action balance as the CPA kernel, with the PC-SAFT
//! hard-sphere contact value `g_hs` and the size-corrected cross parameters of
//! `PCSAFTa_Radoch`.

use azoth_core::{AzothError, Result};

use crate::association::{R, SiteScheme};
use crate::pcsaft::{AVOGADRO, PcsaftComponent};

/// One associating component: its PC-SAFT parameters plus the PC-SAFTa association set.
#[derive(Debug, Clone, PartialEq)]
pub struct PcsaftaComponent {
    /// The PC-SAFT parameters shared with [`crate::pcsaft`].
    pub base: PcsaftComponent,
    /// The association energy, in J/mol, as the databank stores it.
    pub energy: f64,
    /// The dimensionless association volume.
    pub volume: f64,
    /// The number of association sites the table declares.
    pub sites: usize,
    /// The site scheme; `None` is the table's `0` marker.
    pub scheme: Option<SiteScheme>,
}

impl PcsaftaComponent {
    /// Whether this component carries any site the equation can use.
    #[must_use]
    pub fn associates(&self) -> bool {
        self.sites > 0 && self.scheme.is_some()
    }
}

/// A mixture's site layout and allowed pairings.
#[derive(Debug, Clone, PartialEq)]
pub struct PcsaftaAssociation {
    /// The components, one per mixture component.
    pub components: Vec<PcsaftaComponent>,
    /// The first site index of each component.
    pub offsets: Vec<usize>,
    /// The total site count.
    pub total_sites: usize,
}

impl PcsaftaAssociation {
    /// Build the site layout for a mixture.
    #[must_use]
    pub fn new(components: Vec<PcsaftaComponent>) -> Self {
        let mut offsets = Vec::with_capacity(components.len());
        let mut total = 0;
        for component in &components {
            offsets.push(total);
            total += if component.associates() {
                component.sites
            } else {
                0
            };
        }
        Self {
            components,
            offsets,
            total_sites: total,
        }
    }

    fn component_of_site(&self, site: usize) -> usize {
        self.offsets.partition_point(|&offset| offset <= site) - 1
    }

    fn local_site(&self, site: usize) -> usize {
        site - self.offsets[self.component_of_site(site)]
    }

    fn sites_of(&self, component: usize) -> std::ops::Range<usize> {
        let start = self.offsets[component];
        let count = if self.components[component].associates() {
            self.components[component].sites
        } else {
            0
        };
        start..start + count
    }

    fn allowed(&self, a: usize, b: usize) -> bool {
        let ia = self.component_of_site(a);
        let ib = self.component_of_site(b);
        let scheme_a = self.components[ia].scheme.expect("site owner has a scheme");
        let scheme_b = self.components[ib].scheme.expect("site owner has a scheme");
        let la = self.local_site(a);
        let lb = self.local_site(b);
        if ia == ib {
            scheme_a.associates_within(la, lb)
        } else {
            scheme_a.associates_across(la, scheme_b, lb)
        }
    }

    fn delta_matrix(&self, t: f64, g: f64) -> Vec<f64> {
        let sites = self.total_sites;
        let mut delta = vec![0.0; sites * sites];
        for a in 0..sites {
            let ia = self.component_of_site(a);
            let ca = &self.components[ia];
            for b in 0..sites {
                if !self.allowed(a, b) {
                    continue;
                }
                let ib = self.component_of_site(b);
                let cb = &self.components[ib];
                let energy = 0.5 * (ca.energy + cb.energy);
                let sigma = 0.5 * (ca.base.sigma + cb.base.sigma);
                let size = (ca.base.sigma * cb.base.sigma).sqrt() / sigma;
                let beta = (ca.volume * cb.volume).sqrt() * size.powi(3);
                let exponent = (energy / (R * t)).exp() - 1.0;
                delta[a * sites + b] = exponent * sigma.powi(3) * AVOGADRO * beta * g;
            }
        }
        delta
    }
}

/// A solved association state at one volume.
#[derive(Debug, Clone, PartialEq)]
pub struct PcsaftaState {
    /// The converged site fractions, in component order.
    pub site_fractions: Vec<f64>,
    /// `sum_i n_i sum_A (1 - X_ai)`.
    pub hcpatot: f64,
    /// `sum_i n_i sum_A (ln X_ai - X_ai/2 + 1/2)`.
    pub f_assoc: f64,
    /// The hard-sphere contact value `g_hs`.
    pub g_hs: f64,
    /// `d ln g_hs / dv`.
    pub gcpav: f64,
    /// The SI derivative `dF_assoc / dv`.
    pub d_f_assoc_dv: f64,
    /// `dF_assoc / dn_i` for each component.
    pub d_f_assoc_dn: Vec<f64>,
    /// Whether the site balance met its tolerance.
    pub converged: bool,
    /// Sweeps taken by the site balance.
    pub iterations: usize,
}

impl PcsaftaAssociation {
    /// Solve the site balance at one temperature, molar volume and composition.
    ///
    /// `sites` is the working site-fraction vector; it carries the previous iterate in and
    /// the converged fractions out, matching `PhasePCSAFTa.solveX`.
    ///
    /// # Errors
    /// * [`AzothError::OutOfRange`] if the packing fraction is not in `(0, 1)`.
    /// * [`AzothError::SolverNotConverged`] if a site target leaves `(0, 1]` or the sweeps
    ///   cap out.
    pub fn solve(&self, x: &[f64], t: f64, v: f64, sites: &mut [f64]) -> Result<PcsaftaState> {
        if self.total_sites == 0 {
            return Ok(PcsaftaState {
                site_fractions: Vec::new(),
                hcpatot: 0.0,
                f_assoc: 0.0,
                g_hs: 1.0,
                gcpav: 0.0,
                d_f_assoc_dv: 0.0,
                d_f_assoc_dn: vec![0.0; self.components.len()],
                converged: true,
                iterations: 0,
            });
        }
        let md3: f64 = self
            .components
            .iter()
            .zip(x)
            .map(|(component, &fraction)| fraction * component.base.m * component.base.d(t).powi(3))
            .sum();
        let eta = std::f64::consts::PI / 6.0 * AVOGADRO * md3 / v;
        if !(eta > 0.0 && eta < 1.0) {
            return Err(AzothError::OutOfRange {
                field: "v".to_string(),
                value: v,
                detail: format!("the PC-SAFTa packing fraction is {eta}, outside (0, 1)"),
            });
        }
        let one = 1.0 - eta;
        let g = (1.0 - eta / 2.0) / one.powi(3);
        let dg_deta = (2.5 - eta) / one.powi(4);
        let deta_dv = -eta / v;
        let gcpav = dg_deta / g * deta_dv;
        let delta = self.delta_matrix(t, g);

        let count = self.total_sites;
        if sites.len() != count {
            return Err(AzothError::invalid_input(
                "sites",
                format!("a phase with {count} sites needs {count} fractions"),
            ));
        }
        let mut next = vec![0.0; count];
        let mut converged = false;
        let mut iterations: usize = 0;
        for sweep in 1..=100 {
            iterations = sweep;
            let mut error = 0.0_f64;
            for (component_index, component) in self.components.iter().enumerate() {
                for local in 0..if component.associates() {
                    component.sites
                } else {
                    0
                } {
                    let site = self.offsets[component_index] + local;
                    let old = sites[site];
                    let mut sum = 0.0;
                    for (partner_component, &partner_fraction) in x.iter().enumerate() {
                        for partner in self.sites_of(partner_component) {
                            if self.allowed(site, partner) {
                                sum += partner_fraction
                                    * sites[partner]
                                    * delta[site * count + partner];
                            }
                        }
                    }
                    let target = 1.0 / (1.0 + sum / v);
                    if !(target > 0.0 && target <= 1.0) {
                        return Err(AzothError::SolverNotConverged {
                            iterations: iterations as u32,
                            residual: old - target,
                            tolerance: 1.0e-12,
                        });
                    }
                    next[site] = (old * target).sqrt();
                    error = error.max((old / target - 1.0).abs());
                }
            }
            if error < 1.0e-12 {
                converged = true;
                break;
            }
            sites.copy_from_slice(&next);
        }
        if !converged {
            return Err(AzothError::SolverNotConverged {
                iterations: iterations as u32,
                residual: f64::NAN,
                tolerance: 1.0e-12,
            });
        }

        let mut hcpatot = 0.0;
        let mut f_assoc = 0.0;
        for (component_index, _component) in self.components.iter().enumerate() {
            let mut h = 0.0;
            let mut f = 0.0;
            for site in self.sites_of(component_index) {
                let value = sites[site];
                h += 1.0 - value;
                f += value.ln() - 0.5 * value + 0.5;
            }
            hcpatot += x[component_index] * h;
            f_assoc += x[component_index] * f;
        }
        let mut d_f_assoc_dn = vec![0.0; self.components.len()];
        for (component_index, component) in self.components.iter().enumerate() {
            let mut sum_ln = 0.0;
            for site in self.sites_of(component_index) {
                sum_ln += sites[site].ln();
            }
            let deta_dn = std::f64::consts::PI / 6.0
                * AVOGADRO
                * component.base.m
                * component.base.d(t).powi(3)
                / v;
            let dlogg_dn = dg_deta / g * deta_dn;
            d_f_assoc_dn[component_index] = sum_ln - 0.5 * hcpatot * dlogg_dn;
        }
        let d_f_assoc_dv = hcpatot / (2.0 * v) * (1.0 - v * gcpav);
        Ok(PcsaftaState {
            site_fractions: sites.to_vec(),
            hcpatot,
            f_assoc,
            g_hs: g,
            gcpav,
            d_f_assoc_dv,
            d_f_assoc_dn,
            converged,
            iterations,
        })
    }
}

/// Resolve its components' association fields into a [`PcsaftaAssociation`].
///
/// The base PC-SAFT parameters and `kij` remain the caller's; this only carries the
/// association columns and the scheme.
#[must_use]
pub fn association_components(components: Vec<PcsaftaComponent>) -> PcsaftaAssociation {
    PcsaftaAssociation::new(components)
}
