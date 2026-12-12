//! `eos.umr_pru_mc_flash` - the UMR-PRU-MC multiphase flash.
//!
//! Spec: `specs/models/eos/umr_pru_mc_flash.toml`. The fluid is
//! [`crate::databank::umr_pru_mc_mixture_of`]'s: Peng-Robinson with the three-parameter
//! Mathias-Copeman alpha (`attractiveTermNumber = 13`) and the UMR rule on the `_umrmc`
//! tables. The flash is [`crate::tp_multiflash`]'s, because the mercury test fluids
//! include gas/oil/aqueous states; the two-phase `eos.pt_flash` is not enough.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result};

use crate::alpha_term::Alpha;
use crate::cubic::Cubic;
use crate::databank::{
    UmrpruSet, entry, umr_pru_mc_mixture_of, unifac_umrpru_groups,
    unifac_umrpru_parameters_from_groups,
};
use crate::mercury_fluid::MercuryFluidComponent;
use crate::mixing_rule::MixingRule;
use crate::mixture::{Component, Mixture};
use crate::results::UmrPruMcFlashResult;
use crate::tp_multiflash::tp_multiflash;

/// A record slate's UMR-PRU-MC mixture.
///
/// A pseudo row carries its own constants and the class's cut decomposition - `(1, 2)`
/// and `(2, round(MW/0.014) - 2)` - and is labelled `hc`, which is what a TBP fraction
/// is to the phase label. A base row resolves from the databank, so its stated
/// constants are ignored: `MercuryFluidConverter` adds it by name.
///
/// Glycols are refused: the UMR-PRU-MC variant reads `UNIFACcompUMRPRUMC.csv`'s
/// group-assignment override for them, and azoth does not vendor that table.
///
/// # Errors
/// [`AzothError::InvalidInput`] for an empty slate, an unresolved or glycol base row, or
/// a pseudo row without a usable critical set.
pub fn umr_pru_mc_mixture_of_records(records: &[MercuryFluidComponent]) -> Result<Mixture> {
    if records.is_empty() {
        return Err(AzothError::invalid_input(
            "component_records",
            "a mixture needs at least one component",
        ));
    }
    let n = records.len();
    let mut components = Vec::with_capacity(n);
    let mut names = Vec::with_capacity(n);
    let mut groups = Vec::with_capacity(n);
    let mut alpha_params = Vec::with_capacity(n);
    for (index, record) in records.iter().enumerate() {
        let name = record.name.trim().to_string();
        if name.is_empty() {
            return Err(AzothError::invalid_input(
                format!("component_records[{index}].name"),
                "a component needs a name",
            ));
        }
        let pseudo = record.pseudo_component || name.ends_with("_PC");
        if pseudo {
            if !record.molar_mass.is_finite() || record.molar_mass <= 0.0 {
                return Err(AzothError::invalid_input(
                    format!("component_records[{index}].molar_mass"),
                    "a pseudo-component's group decomposition reads a finite positive molar mass",
                ));
            }
            if !record.acentric_factor.is_finite() {
                return Err(AzothError::invalid_input(
                    format!("component_records[{index}].acentric_factor"),
                    "a pseudo-component needs a finite acentric factor",
                ));
            }
            let component = Component::new(
                kelvins(record.critical_temperature),
                pascals(record.critical_pressure),
                record.acentric_factor,
            )?
            .with_molar_mass(Some(record.molar_mass))
            .with_class("hc".to_string());
            let count = ((record.molar_mass / 0.014).round() as i64 - 2).max(0);
            groups.push(vec![(1, 2), (2, count)]);
            alpha_params.push(Vec::new());
            components.push(component);
        } else {
            if matches!(name.to_ascii_lowercase().as_str(), "meg" | "deg" | "teg") {
                return Err(AzothError::invalid_input(
                    "component_records",
                    format!(
                        "`{name}` is outside the sequence of the vendored UMR-PRU-MC \
                         UNIFAC decomposition; the fluid does not support glycols"
                    ),
                ));
            }
            let resolved = entry(&name, None)?;
            components.push(resolved.component()?);
            groups.push(unifac_umrpru_groups(&name)?);
            alpha_params.push(resolved.mc_pr.to_vec());
        }
        names.push(name);
    }
    let unifac = unifac_umrpru_parameters_from_groups(&groups, UmrpruSet::Umrmc)?;
    let mut mixture = Mixture::new(components, vec![0.0; n * n])?
        .with_names(names)
        .with_cubic(Cubic::Pr)
        .with_alpha(Alpha::MatCopPr)
        .with_mixing_rule(MixingRule::Umr {
            kij: vec![0.0; n * n],
            unifac,
            quadratic_co_volume: true,
        });
    for (index, params) in alpha_params.into_iter().enumerate() {
        if !params.is_empty() {
            mixture = mixture.with_alpha_params_at(index, params);
        }
    }
    Ok(mixture)
}

/// The UMR-PRU-MC flash at a temperature and pressure.
///
/// The fluid is stated either by databank names or by a record slate, exactly one.
///
/// # Errors
/// As [`crate::tp_multiflash::tp_multiflash`], plus a name the databank cannot resolve,
/// a component with no `_umrmc` UNIFAC group decomposition, or both/neither fluid input.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn umr_pru_mc_flash(
    components: &[&str],
    component_records: &[MercuryFluidComponent],
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
) -> Result<UmrPruMcFlashResult> {
    let mixture = match (components.is_empty(), component_records.is_empty()) {
        (false, true) => umr_pru_mc_mixture_of(components)?.0,
        (true, false) => umr_pru_mc_mixture_of_records(component_records)?,
        _ => {
            return Err(AzothError::invalid_input(
                "components",
                "state exactly one of `components` and `component_records`",
            ));
        }
    };
    let result = tp_multiflash(&mixture, T, P, z)?;
    Ok(UmrPruMcFlashResult {
        phase_count: result.phase_count,
        phase_fractions: result.phase_fractions,
        x: result.x,
        z_factor: result.z_factor,
        ln_phi: result.ln_phi,
        seeded: result.seeded,
        tm: result.tm,
        iterations: result.iterations,
        residual: result.residual,
        min_t_over_tc: result.min_t_over_tc,
        warnings: result.warnings,
    })
}
