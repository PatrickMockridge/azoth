//! `process.simple_amine_absorber` - NeqSim's SimpleAmineAbsorber as a registered id.
//!
//! Spec: `specs/models/process/simple_amine_absorber.toml`. The class's stream run
//! removes stated fractions of CO2/H2S into a lean amine, and its screening methods
//! compute loadings, circulation, packing, demister, temperature margin and checks.

use azoth_core::units::{
    Length, MassDensity, MolarEnergy, MolarMass, Pressure, TemperatureInterval,
    ThermodynamicTemperature, Velocity, VolumeRate, cubic_meters_per_hour, cubic_meters_per_second,
    meters, meters_per_second,
};
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};
use serde::Serialize;

use crate::amine_treating::{
    StreamState, clamp, collect_stream, component_flows, find_component, flash_outlet, normalise,
    require_finite,
};
use crate::executor::json::{optional_scalar, scalar, warnings as wire_warnings};
use crate::model_gen;

/// Maximum demister K-factor, m/s (`SimpleAmineAbsorber.maxDemisterKFactor`).
pub(crate) const MAX_DEMISTER_K_FACTOR: f64 = 0.08;
/// Class default amine concentration, wt%.
const DEFAULT_CONCENTRATION_WT_PCT: f64 = 50.0;
/// Class default CO2 removal efficiency.
const DEFAULT_CO2_EFFICIENCY: f64 = 0.90;
/// Class default H2S removal efficiency.
const DEFAULT_H2S_EFFICIENCY: f64 = 0.99;
/// Class default foaming design margin.
const DEFAULT_FOAMING_MARGIN: f64 = 0.20;
/// Class default maximum packing height per section, m.
const DEFAULT_MAX_PACKING_HEIGHT_M: f64 = 5.5;
/// Class default lean amine loading.
const DEFAULT_LEAN_LOADING: f64 = 0.01;
/// Class default approach to equilibrium.
const DEFAULT_APPROACH: f64 = 0.70;
/// Class default temperature margin, K.
const DEFAULT_TEMPERATURE_MARGIN_K: f64 = 6.0;
/// Class default amine component name.
const DEFAULT_AMINE_TYPE: &str = "MDEA";

/// Result of `process.simple_amine_absorber`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimpleAmineAbsorberResult {
    /// Sweet gas outlet molar flow, mol/s; absent without sour gas or a zero-total outlet.
    pub sweet_gas_n: Option<f64>,
    /// Sweet gas outlet composition over `sour_gas_components`.
    pub sweet_gas_z: Option<Vec<f64>>,
    /// Sweet gas outlet pressure.
    #[serde(serialize_with = "optional_scalar")]
    pub sweet_gas_p: Option<Pressure>,
    /// Sweet gas outlet temperature.
    #[serde(serialize_with = "optional_scalar")]
    pub sweet_gas_t: Option<ThermodynamicTemperature>,
    /// Sweet gas outlet molar enthalpy from the PR TP flash.
    #[serde(serialize_with = "optional_scalar")]
    pub sweet_gas_h: Option<MolarEnergy>,
    /// Rich amine outlet molar flow, mol/s; absent without a lean amine stream.
    pub rich_amine_n: Option<f64>,
    /// Rich amine outlet composition over `lean_amine_components`.
    pub rich_amine_z: Option<Vec<f64>>,
    /// Rich amine outlet pressure.
    #[serde(serialize_with = "optional_scalar")]
    pub rich_amine_p: Option<Pressure>,
    /// Rich amine outlet temperature.
    #[serde(serialize_with = "optional_scalar")]
    pub rich_amine_t: Option<ThermodynamicTemperature>,
    /// Rich amine outlet molar enthalpy from the PR TP flash.
    #[serde(serialize_with = "optional_scalar")]
    pub rich_amine_h: Option<MolarEnergy>,
    /// `calcRichAmineLoading` result; default 0.0.
    pub rich_amine_loading: f64,
    /// `calcRequiredCirculationRate` result, m3/h; default 0.0.
    #[serde(serialize_with = "scalar")]
    pub required_circulation_rate: VolumeRate,
    /// `calcPackingHeight` total height, m; default 0.0.
    #[serde(serialize_with = "scalar")]
    pub required_packing_height: Length,
    /// `calcPackingHeight` section count, clamped at 1; default 1.
    pub number_of_packing_sections: usize,
    /// `calcDemisterKFactor` result, m/s; default 0.0.
    #[serde(serialize_with = "scalar")]
    pub calculated_demister_k_factor: Velocity,
    /// `isDemisterWithinLimit`: K <= 0.08.
    pub demister_within_limit: bool,
    /// `checkAmineTemperatureMargin` result; false without the pair.
    pub amine_temperature_adequate: bool,
    /// `getEffectiveGasCapacityWithFoamingMargin`; absent without `design_gas_flow`.
    #[serde(serialize_with = "optional_scalar")]
    pub effective_gas_capacity: Option<VolumeRate>,
    /// `validateDesign` `foaming_margin` check.
    pub check_foaming_margin: bool,
    /// `validateDesign` `packing_height` check; absent when required height is not positive.
    pub check_packing_height: Option<bool>,
    /// `validateDesign` `approach_to_equilibrium` check.
    pub check_approach_to_equilibrium: bool,
    /// `validateDesign` `demister_kfactor` check; absent when calculated K is not positive.
    pub check_demister_kfactor: Option<bool>,
    /// `validateDesign` `amine_temperature` check.
    pub check_amine_temperature: bool,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

fn acid_gas_moles(components: &[String], n: f64, z: &[f64]) -> f64 {
    ["CO2", "H2S"]
        .iter()
        .filter_map(|name| find_component(components, name))
        .map(|index| n * z[index])
        .sum()
}

fn require_group<T>(
    values: [(&'static str, Option<T>); 3],
    parameter: &'static str,
) -> Result<Option<[T; 3]>> {
    if values.iter().all(|(_, value)| value.is_none()) {
        return Ok(None);
    }
    let missing = values
        .iter()
        .find(|(_, value)| value.is_none())
        .map(|(name, _)| *name);
    if let Some(name) = missing {
        return Err(AzothError::invalid_input(
            name,
            format!(
                "{parameter} takes {} together",
                values
                    .iter()
                    .map(|(field, _)| *field)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let mut iter = values.into_iter().map(|(_, value)| value);
    match (
        iter.next().flatten(),
        iter.next().flatten(),
        iter.next().flatten(),
    ) {
        (Some(a), Some(b), Some(c)) => Ok(Some([a, b, c])),
        _ => Err(AzothError::invalid_input(
            parameter,
            "a required group member is missing",
        )),
    }
}

fn require_pair<T>(
    values: [(&'static str, Option<T>); 2],
    parameter: &'static str,
) -> Result<Option<[T; 2]>> {
    if values.iter().all(|(_, value)| value.is_none()) {
        return Ok(None);
    }
    let missing = values
        .iter()
        .find(|(_, value)| value.is_none())
        .map(|(name, _)| *name);
    if let Some(name) = missing {
        return Err(AzothError::invalid_input(
            name,
            format!(
                "{parameter} takes {} together",
                values
                    .iter()
                    .map(|(field, _)| *field)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    let mut iter = values.into_iter().map(|(_, value)| value);
    match (iter.next().flatten(), iter.next().flatten()) {
        (Some(a), Some(b)) => Ok(Some([a, b])),
        _ => Err(AzothError::invalid_input(
            parameter,
            "a required group member is missing",
        )),
    }
}

type FlashFields = (
    f64,
    Vec<f64>,
    Pressure,
    ThermodynamicTemperature,
    MolarEnergy,
);

fn flash_fields(stream: &StreamState, z: Vec<f64>, n: f64) -> Result<Option<FlashFields>> {
    let Some(stream) = flash_outlet(&stream.components, &z, n, stream.p, stream.t)? else {
        return Ok(None);
    };
    Ok(Some((stream.n, stream.z, stream.p, stream.t, stream.h)))
}

/// The simple amine absorber: acid-gas removal run and screening surface.
///
/// # Errors
/// `InvalidInput` for a partial stream or screening group, mismatched component and
/// composition lengths, an unknown amine component, a non-finite input, or a refused
/// maximum packing height; whatever the databank or PR flash refuses.
#[allow(clippy::too_many_arguments)] // one parameter per declared input
pub fn simple_amine_absorber(
    sour_gas_components: &[String],
    sour_gas_n: Option<f64>,
    sour_gas_z: Option<&[f64]>,
    sour_gas_p: Option<Pressure>,
    sour_gas_t: Option<ThermodynamicTemperature>,
    lean_amine_components: &[String],
    lean_amine_n: Option<f64>,
    lean_amine_z: Option<&[f64]>,
    lean_amine_p: Option<Pressure>,
    lean_amine_t: Option<ThermodynamicTemperature>,
    amine_concentration_wt_pct: Option<f64>,
    co2_removal_efficiency: Option<f64>,
    h2s_removal_efficiency: Option<f64>,
    foaming_design_margin: Option<f64>,
    max_packing_height_per_section: Option<Length>,
    lean_amine_loading: Option<f64>,
    approach_to_equilibrium: Option<f64>,
    amine_temperature_margin: Option<TemperatureInterval>,
    equilibrium_loading: Option<f64>,
    acid_gas_mol_flow: Option<f64>,
    amine_solution_density: Option<MassDensity>,
    amine_molar_mass: Option<MolarMass>,
    htu: Option<Length>,
    ntu: Option<f64>,
    gas_velocity: Option<Velocity>,
    gas_density: Option<MassDensity>,
    liquid_density: Option<MassDensity>,
    gas_feed_temperature: Option<ThermodynamicTemperature>,
    amine_inlet_temperature: Option<ThermodynamicTemperature>,
    design_gas_flow: Option<VolumeRate>,
    amine_type: Option<&str>,
) -> Result<SimpleAmineAbsorberResult> {
    let spec = &model_gen::SIMPLE_AMINE_ABSORBER_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "sour_gas_n" => sour_gas_n,
            "sour_gas_p" => sour_gas_p.map(|value| value.value),
            "sour_gas_t" => sour_gas_t.map(|value| value.value),
            "lean_amine_n" => lean_amine_n,
            "lean_amine_p" => lean_amine_p.map(|value| value.value),
            "lean_amine_t" => lean_amine_t.map(|value| value.value),
            "max_packing_height_per_section" => {
                max_packing_height_per_section.map(|value| value.value)
            }
            "gas_density" => gas_density.map(|value| value.value),
            "liquid_density" => liquid_density.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    for (name, value) in [
        ("sour_gas_n", sour_gas_n),
        ("sour_gas_p", sour_gas_p.map(|value| value.value)),
        ("sour_gas_t", sour_gas_t.map(|value| value.value)),
        ("lean_amine_n", lean_amine_n),
        ("lean_amine_p", lean_amine_p.map(|value| value.value)),
        ("lean_amine_t", lean_amine_t.map(|value| value.value)),
        ("amine_concentration_wt_pct", amine_concentration_wt_pct),
        ("co2_removal_efficiency", co2_removal_efficiency),
        ("h2s_removal_efficiency", h2s_removal_efficiency),
        ("foaming_design_margin", foaming_design_margin),
        (
            "max_packing_height_per_section",
            max_packing_height_per_section.map(|value| value.value),
        ),
        ("lean_amine_loading", lean_amine_loading),
        ("approach_to_equilibrium", approach_to_equilibrium),
        (
            "amine_temperature_margin",
            amine_temperature_margin.map(|value| value.value),
        ),
        ("equilibrium_loading", equilibrium_loading),
        ("acid_gas_mol_flow", acid_gas_mol_flow),
        (
            "amine_solution_density",
            amine_solution_density.map(|value| value.value),
        ),
        (
            "amine_molar_mass",
            amine_molar_mass.map(|value| value.value),
        ),
        ("htu", htu.map(|value| value.value)),
        ("ntu", ntu),
        ("gas_velocity", gas_velocity.map(|value| value.value)),
        ("gas_density", gas_density.map(|value| value.value)),
        ("liquid_density", liquid_density.map(|value| value.value)),
        (
            "gas_feed_temperature",
            gas_feed_temperature.map(|value| value.value),
        ),
        (
            "amine_inlet_temperature",
            amine_inlet_temperature.map(|value| value.value),
        ),
        ("design_gas_flow", design_gas_flow.map(|value| value.value)),
    ] {
        if let Some(value) = value {
            require_finite(name, value)?;
        }
    }

    let sour_gas = collect_stream(
        sour_gas_components,
        sour_gas_n,
        sour_gas_z,
        sour_gas_p,
        sour_gas_t,
        "sour_gas",
    )?;
    let lean_amine = collect_stream(
        lean_amine_components,
        lean_amine_n,
        lean_amine_z,
        lean_amine_p,
        lean_amine_t,
        "lean_amine",
    )?;

    let concentration = clamp(
        amine_concentration_wt_pct.unwrap_or(DEFAULT_CONCENTRATION_WT_PCT),
        10.0,
        60.0,
    );
    let co2_eff = clamp(
        co2_removal_efficiency.unwrap_or(DEFAULT_CO2_EFFICIENCY),
        0.0,
        1.0,
    );
    let h2s_eff = clamp(
        h2s_removal_efficiency.unwrap_or(DEFAULT_H2S_EFFICIENCY),
        0.0,
        1.0,
    );
    let foaming = clamp(
        foaming_design_margin.unwrap_or(DEFAULT_FOAMING_MARGIN),
        0.0,
        0.5,
    );
    let lean_loading = lean_amine_loading.unwrap_or(DEFAULT_LEAN_LOADING).max(0.0);
    let approach = clamp(
        approach_to_equilibrium.unwrap_or(DEFAULT_APPROACH),
        0.1,
        1.0,
    );
    let max_packing = max_packing_height_per_section
        .map(|value| value.value)
        .unwrap_or(DEFAULT_MAX_PACKING_HEIGHT_M);
    if max_packing <= 0.0 {
        return Err(AzothError::invalid_input(
            "max_packing_height_per_section",
            "calcPackingHeight divides by the maximum packing height per section",
        ));
    }
    let temperature_margin = amine_temperature_margin
        .map(|value| value.value)
        .unwrap_or(DEFAULT_TEMPERATURE_MARGIN_K);
    let amine_type = amine_type.unwrap_or(DEFAULT_AMINE_TYPE);

    let mut rich_loading = match equilibrium_loading {
        Some(equilibrium) => lean_loading + (equilibrium - lean_loading) * approach,
        None => 0.0,
    };

    let circulation = require_group(
        [
            ("acid_gas_mol_flow", acid_gas_mol_flow),
            (
                "amine_solution_density",
                amine_solution_density.map(|value| value.value),
            ),
            (
                "amine_molar_mass",
                amine_molar_mass.map(|value| value.value),
            ),
        ],
        "calcRequiredCirculationRate",
    )?;

    let packing = require_pair(
        [("htu", htu.map(|value| value.value)), ("ntu", ntu)],
        "calcPackingHeight",
    )?;
    let (packing_height, packing_sections) = match packing {
        Some([htu_value, ntu_value]) => {
            let height = htu_value * ntu_value;
            require_finite("required_packing_height", height)?;
            let ratio = height / max_packing;
            let sections = if ratio.is_nan() {
                1usize
            } else {
                let ceiled = ratio.ceil();
                let java = if ceiled > f64::from(i32::MAX) {
                    i32::MAX
                } else if ceiled < f64::from(i32::MIN) {
                    i32::MIN
                } else {
                    ceiled as i32
                };
                java.max(1) as usize
            };
            (height, sections)
        }
        None => (0.0, 1),
    };

    let demister = require_group(
        [
            ("gas_velocity", gas_velocity.map(|value| value.value)),
            ("gas_density", gas_density.map(|value| value.value)),
            ("liquid_density", liquid_density.map(|value| value.value)),
        ],
        "calcDemisterKFactor",
    )?;
    let calculated_k = match demister {
        Some([velocity, gas_density_value, liquid_density_value]) => {
            if liquid_density_value <= gas_density_value {
                0.0
            } else {
                velocity * (gas_density_value / (liquid_density_value - gas_density_value)).sqrt()
            }
        }
        None => 0.0,
    };

    let temperature_pair = require_pair(
        [
            (
                "gas_feed_temperature",
                gas_feed_temperature.map(|value| value.value),
            ),
            (
                "amine_inlet_temperature",
                amine_inlet_temperature.map(|value| value.value),
            ),
        ],
        "checkAmineTemperatureMargin",
    )?;
    let temperature_adequate = match temperature_pair {
        Some([gas_feed, amine_inlet]) => (amine_inlet - gas_feed) >= temperature_margin,
        None => false,
    };

    let effective_capacity =
        design_gas_flow.map(|flow| cubic_meters_per_second(flow.value * (1.0 + foaming)));

    let check_packing_height = if packing_height > 0.0 {
        Some(packing_height / packing_sections as f64 <= max_packing)
    } else {
        None
    };
    let demister_within = calculated_k <= MAX_DEMISTER_K_FACTOR;

    let mut sweet_gas = None;
    let mut rich_amine = None;
    if let Some(sour) = &sour_gas {
        let mut flows = component_flows(sour);
        if let Some(index) = find_component(&sour.components, "co2") {
            flows[index] *= 1.0 - co2_eff;
        }
        if let Some(index) = find_component(&sour.components, "h2s") {
            flows[index] *= 1.0 - h2s_eff;
        }
        if let Some((n, z)) = normalise(&flows) {
            sweet_gas = flash_fields(sour, z, n)?;
        }
        if let Some(lean) = &lean_amine {
            let mut rich_flows = component_flows(lean);
            if let Some(index) = find_component(&sour.components, "co2") {
                let removed = sour.n * sour.z[index] * co2_eff;
                if let Some(rich_index) = find_component(&lean.components, "co2") {
                    rich_flows[rich_index] += removed;
                } else if removed > 0.0 {
                    warnings.push(Warning::new(
                        WarningCode::OutOfValidRange,
                        "Lean amine stream has no CO2 component; removed CO2 is left out of the \
                         rich amine stream",
                    ));
                }
            }
            if let Some(index) = find_component(&sour.components, "h2s") {
                let removed = sour.n * sour.z[index] * h2s_eff;
                if let Some(rich_index) = find_component(&lean.components, "h2s") {
                    rich_flows[rich_index] += removed;
                } else if removed > 0.0 {
                    warnings.push(Warning::new(
                        WarningCode::OutOfValidRange,
                        "Lean amine stream has no H2S component; removed H2S is left out of the \
                         rich amine stream",
                    ));
                }
            }
            if let Some((n, z)) = normalise(&rich_flows) {
                rich_amine = flash_fields(lean, z, n)?;
            }
        }
    } else if let Some(lean) = &lean_amine {
        rich_amine = flash_fields(lean, lean.z.clone(), lean.n)?;
    }

    let mut auto_circulation = 0.0;
    if sour_gas.is_some()
        && let (Some(lean), Some((rich_n, rich_z, _, _, _))) = (&lean_amine, &rich_amine)
        && let Some(amine_index) = find_component(&lean.components, amine_type)
    {
        let amine_moles = *rich_n * rich_z[amine_index];
        if amine_moles.is_finite() && amine_moles > 0.0 {
            let acid = acid_gas_moles(&lean.components, *rich_n, rich_z);
            let auto_loading = acid / amine_moles;
            if equilibrium_loading.is_none() {
                rich_loading = auto_loading;
            }
            let pickup = acid - acid_gas_moles(&lean.components, lean.n, &lean.z);
            if pickup > 0.0
                && let Some(lean_flash) =
                    flash_outlet(&lean.components, &lean.z, lean.n, lean.p, lean.t)?
            {
                let has_gas = lean_flash
                    .vapour_fraction
                    .is_some_and(|fraction| fraction > 0.0);
                if !has_gas {
                    let density = lean_flash.corrected_density()?;
                    let molar_mass = azoth_eos::databank::entry(amine_type, None)?
                        .molar_mass
                        .ok_or_else(|| {
                            AzothError::property_unavailable(
                                amine_type,
                                "molar_mass",
                                "the named amine component carries no molar mass",
                            )
                        })?;
                    let net = auto_loading - lean_loading;
                    if density.is_finite() && density > 0.0 && net > 0.0 && molar_mass > 0.0 {
                        let amine_mol_per_m3 = density * (concentration / 100.0) / molar_mass;
                        auto_circulation = (pickup * 3600.0) / (amine_mol_per_m3 * net);
                    }
                }
            }
        }
    }
    let circulation_rate_m3h = if let Some([acid_flow, density, molar_mass]) = circulation {
        let net = rich_loading - lean_loading;
        if net <= 0.0 || density <= 0.0 || molar_mass <= 0.0 {
            0.0
        } else {
            let amine_mol_per_m3 = density * (concentration / 100.0) / molar_mass;
            (acid_flow * 3600.0) / (amine_mol_per_m3 * net)
        }
    } else {
        auto_circulation
    };

    Ok(SimpleAmineAbsorberResult {
        sweet_gas_n: sweet_gas.as_ref().map(|value| value.0),
        sweet_gas_z: sweet_gas.as_ref().map(|value| value.1.clone()),
        sweet_gas_p: sweet_gas.as_ref().map(|value| value.2),
        sweet_gas_t: sweet_gas.as_ref().map(|value| value.3),
        sweet_gas_h: sweet_gas.as_ref().map(|value| value.4),
        rich_amine_n: rich_amine.as_ref().map(|value| value.0),
        rich_amine_z: rich_amine.as_ref().map(|value| value.1.clone()),
        rich_amine_p: rich_amine.as_ref().map(|value| value.2),
        rich_amine_t: rich_amine.as_ref().map(|value| value.3),
        rich_amine_h: rich_amine.as_ref().map(|value| value.4),
        rich_amine_loading: rich_loading,
        required_circulation_rate: cubic_meters_per_hour(circulation_rate_m3h),
        required_packing_height: meters(packing_height),
        number_of_packing_sections: packing_sections,
        calculated_demister_k_factor: meters_per_second(calculated_k),
        demister_within_limit: demister_within,
        amine_temperature_adequate: temperature_adequate,
        effective_gas_capacity: effective_capacity,
        check_foaming_margin: foaming >= 0.10,
        check_packing_height,
        check_approach_to_equilibrium: approach <= 0.80,
        check_demister_kfactor: (calculated_k > 0.0).then_some(demister_within),
        check_amine_temperature: temperature_adequate,
        warnings,
    })
}
