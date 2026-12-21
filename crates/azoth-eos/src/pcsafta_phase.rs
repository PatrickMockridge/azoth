//! `eos.pcsafta_phase` - associating PC-SAFT's phase state.
//!
//! `SystemPCSAFTa` builds `PhasePCSAFTa`, which adds the Wertheim association term to
//! [`crate::pcsaft`]. The volume solve brackets packing fraction and the site balance
//! runs at every trial volume, as `PhasePCSAFTa.molarVolume` does.

use azoth_core::units::{Pressure, ThermodynamicTemperature, cubic_meters_per_mole};
use azoth_core::{AzothError, Result};

use crate::association::{R, SiteScheme};
use crate::mixture::RootSide;
use crate::pcsaft::{AVOGADRO, PcsaftComponent};
use crate::pcsaft_phase::{molar_volume as base_molar_volume, side_of};
use crate::pcsafta::{PcsaftaAssociation, PcsaftaComponent, PcsaftaState};
use crate::results::PcsaftaPhaseResult;

/// Resolve names to the PC-SAFT base and PC-SAFTa association parameters.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if a name is not in the databank or has no PC-SAFT set.
pub fn parameters_of(names: &[&str]) -> Result<(Vec<PcsaftaComponent>, Vec<f64>)> {
    let mut components = Vec::with_capacity(names.len());
    for name in names {
        let entry = crate::databank::entry(name, None)?;
        let base = PcsaftComponent {
            m: entry.m_saft,
            sigma: entry.sigma_saft,
            epsik: entry.epsik_saft,
        };
        if !base.has_parameters() {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "`{name}` has no PC-SAFT parameters (m, sigma and epsilon/k are the \
                     table's zero marker)"
                ),
            ));
        }
        components.push(PcsaftaComponent {
            base,
            energy: entry.association_energy_pcsaft,
            volume: entry.association_volume_pcsaft,
            sites: entry.association_sites.max(0.0) as usize,
            scheme: SiteScheme::from_databank_name(&entry.association_scheme),
        });
    }
    Ok((components, crate::databank::pcsaft_kij(names)))
}

/// Associating PC-SAFT at a temperature, a pressure and a composition.
///
/// # Errors
/// * [`AzothError::InvalidInput`] as [`parameters_of`], or if `z` is not one entry per
///   component or does not sum to one.
/// * [`AzothError::OutOfRange`] if `T` or `P` is not positive, or no root exists on the
///   requested side.
pub fn pcsafta_phase(
    components: &[String],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    compressed_phase: &str,
) -> Result<PcsaftaPhaseResult> {
    let spec = &crate::model_gen::PCSAFTA_PHASE_SPEC;
    let mut warnings = Vec::new();
    azoth_core::range::apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (parameters, kij) = parameters_of(&names)?;
    let side = side_of(compressed_phase)?;
    let mut result = phase_state_of(&parameters, &kij, t, p, z, side)?;
    warnings.extend(result.warnings);
    result.warnings = warnings;
    Ok(result)
}

/// The same state, for a caller that resolved the association parameters itself.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not one entry per component or does not sum to
///   one.
/// * [`AzothError::OutOfRange`] as [`crate::pcsaft::state`] and the volume solve.
pub fn phase_state_of(
    components: &[PcsaftaComponent],
    kij: &[f64],
    t: ThermodynamicTemperature,
    p: Pressure,
    z: &[f64],
    side: RootSide,
) -> Result<PcsaftaPhaseResult> {
    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a mixture of {n} components needs {n} mole fractions, but z has {}",
                z.len()
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-9 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. Renormalising them here would \
                 make a composition error invisible in every number downstream, so it is \
                 refused instead"
            ),
        ));
    }
    let base: Vec<PcsaftComponent> = components.iter().map(|c| c.base).collect();
    let association = PcsaftaAssociation::new(components.to_vec());
    let mut sites = vec![1.0; association.total_sites];

    let (v, z_factor, state) = if association.total_sites == 0 {
        let solved = base_molar_volume(&base, kij, z, t.value, p.value, side)?;
        let association_state = association.solve(z, t.value, solved.v, &mut sites)?;
        (solved.v, solved.z, association_state)
    } else {
        molar_volume_with_association(
            &base,
            &association,
            kij,
            z,
            t.value,
            p.value,
            side,
            &mut sites,
        )?
    };

    let r_t = R * t.value;
    let z_base = crate::pcsaft::pressure_over_rt(&base, kij, z, t.value, v)? * v;
    let mut ln_phi = crate::pcsaft::ln_fugacity_coefficients(&base, kij, z, t.value, v)?;
    for (index, value) in ln_phi.iter_mut().enumerate() {
        *value += state.d_f_assoc_dn[index] + z_base.ln() - z_factor.ln();
    }
    let (h_over_rt, s_over_r) =
        crate::pcsaft_phase::departure(&base, kij, z, t.value, v, z_factor)?;
    Ok(PcsaftaPhaseResult {
        z_factor,
        ln_phi,
        v: cubic_meters_per_mole(v),
        h_res: azoth_core::units::joules_per_mole(h_over_rt * r_t),
        s_res: azoth_core::units::joules_per_mole_kelvin((s_over_r - state.f_assoc) * R),
        warnings: Vec::new(),
    })
}

#[allow(clippy::too_many_arguments)]
fn molar_volume_with_association(
    base: &[PcsaftComponent],
    association: &PcsaftaAssociation,
    kij: &[f64],
    x: &[f64],
    t: f64,
    p: f64,
    side: RootSide,
    sites: &mut [f64],
) -> Result<(f64, f64, PcsaftaState)> {
    let d: Vec<f64> = base.iter().map(|component| component.d(t)).collect();
    let md3: f64 = x
        .iter()
        .zip(base)
        .zip(&d)
        .map(|((&fraction, component), diameter)| fraction * component.m * diameter.powi(3))
        .sum();
    let packed_si = std::f64::consts::PI / 6.0 * AVOGADRO * md3;
    let gas = side == RootSide::Vapour;
    let mut eta = if gas {
        (packed_si * p / (R * t)).min(0.1)
    } else {
        0.6
    };
    let mut lower = 0.0;
    let mut upper = 0.95;
    let mut bracketed = false;
    for iteration in 0..500 {
        let v = packed_si / eta;
        let state = association.solve(x, t, v, sites)?;
        let base_over_rt = crate::pcsaft::pressure_over_rt(base, kij, x, t, v)?;
        let total_over_rt = base_over_rt - state.d_f_assoc_dv;
        let residual = R * t * total_over_rt - p;
        let tolerance = 1.0e-10 * p.max(1.0e5);
        if !residual.is_finite() {
            return Err(AzothError::SolverNotConverged {
                iterations: iteration + 1,
                residual,
                tolerance,
            });
        }
        if residual.abs() < tolerance {
            return Ok((v, p * v / (R * t), state));
        }
        if residual > 0.0 {
            upper = eta;
            bracketed |= gas;
        } else {
            lower = eta;
            bracketed |= !gas;
        }
        eta = if bracketed {
            (lower + upper) / 2.0
        } else if gas {
            upper.min(eta * 1.1)
        } else {
            eta / 1.1
        };
    }
    Err(AzothError::SolverNotConverged {
        iterations: 500,
        residual: f64::NAN,
        tolerance: 1.0e-10 * p.max(1.0e5),
    })
}
