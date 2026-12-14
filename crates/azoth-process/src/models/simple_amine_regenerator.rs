//! `process.simple_amine_regenerator` - NeqSim's SimpleAmineRegenerator as a registered id.
//!
//! Spec: `specs/models/process/simple_amine_regenerator.toml`. The class strips CO2/H2S
//! from a rich amine, publishes the lean outlet and acid-gas overhead, and splits the
//! reboiler duty into desorption, sensible and stripping-steam terms.

use azoth_core::units::{
    AvailableEnergy, MolarEnergy, Power, Pressure, ThermodynamicTemperature, joules_per_kilogram,
    kelvins, watts,
};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::amine_treating::{
    clamp, collect_stream, component_flows, find_component, flash_outlet, is_amine_component,
    mass_flow, normalise, require_finite,
};
use crate::executor::json::{optional_scalar, scalar, warnings as wire_warnings};
use crate::model_gen;

/// Class default amine concentration, wt%.
const DEFAULT_CONCENTRATION_WT_PCT: f64 = 50.0;
/// Class default lean loading target.
const DEFAULT_LEAN_LOADING_TARGET: f64 = 0.01;
/// Class default regeneration efficiency.
const DEFAULT_REGENERATION_EFFICIENCY: f64 = 0.95;
/// Class default reboiler temperature, K (120.0 degC).
const DEFAULT_REBOILER_TEMPERATURE_K: f64 = 393.15;
/// Class default condenser temperature, K (50.0 degC).
const DEFAULT_CONDENSER_TEMPERATURE_K: f64 = 323.15;
/// Class default stripping-steam to CO2 molar ratio.
const DEFAULT_STRIPPING_STEAM_MOL_RATIO: f64 = 1.5;
/// Class `CO2_MOLAR_MASS_KG_PER_MOL`.
const CO2_MOLAR_MASS_KG_PER_MOL: f64 = 0.04401;
/// Class `OVERHEAD_WATER_MOL_RATIO` (no setter).
const OVERHEAD_WATER_MOL_RATIO: f64 = 0.10;
/// Class `AMINE_CP_KJ_PER_KG_K`, converted to J/(kg*K).
const AMINE_CP_J_PER_KG_K: f64 = 3800.0;
/// Class `WATER_LATENT_HEAT_KJ_PER_MOL`, converted to J/mol.
const WATER_LATENT_HEAT_J_PER_MOL: f64 = 40700.0;

/// Result of `process.simple_amine_regenerator`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimpleAmineRegeneratorResult {
    /// CO2 moles over amine moles in the rich stream.
    pub rich_loading: f64,
    /// CO2 moles over amine moles after stripping.
    pub lean_loading: f64,
    /// Lean amine outlet molar flow, mol/s.
    pub lean_amine_n: f64,
    /// Lean amine outlet composition over `rich_amine_components`.
    pub lean_amine_z: Vec<f64>,
    /// Lean amine outlet pressure, Pa.
    #[serde(serialize_with = "scalar")]
    pub lean_amine_p: Pressure,
    /// Lean amine outlet temperature, K.
    #[serde(serialize_with = "scalar")]
    pub lean_amine_t: ThermodynamicTemperature,
    /// Lean amine outlet molar enthalpy, J/mol.
    #[serde(serialize_with = "scalar")]
    pub lean_amine_h: MolarEnergy,
    /// Acid-gas overhead molar flow, mol/s; absent when nothing is stripped.
    pub acid_gas_n: Option<f64>,
    /// Acid-gas overhead composition over `rich_amine_components`.
    pub acid_gas_z: Option<Vec<f64>>,
    /// Acid-gas overhead pressure, Pa.
    #[serde(serialize_with = "optional_scalar")]
    pub acid_gas_p: Option<Pressure>,
    /// Acid-gas overhead temperature, K.
    #[serde(serialize_with = "optional_scalar")]
    pub acid_gas_t: Option<ThermodynamicTemperature>,
    /// Acid-gas overhead molar enthalpy, J/mol.
    #[serde(serialize_with = "optional_scalar")]
    pub acid_gas_h: Option<MolarEnergy>,
    /// Desorption duty, W.
    #[serde(serialize_with = "scalar")]
    pub desorption_duty: Power,
    /// Sensible heating duty, W.
    #[serde(serialize_with = "scalar")]
    pub sensible_duty: Power,
    /// Stripping-steam latent duty, W.
    #[serde(serialize_with = "scalar")]
    pub stripping_duty: Power,
    /// Total reboiler duty, W.
    #[serde(serialize_with = "scalar")]
    pub reboiler_duty: Power,
    /// Specific reboiler duty, J/kg CO2.
    #[serde(serialize_with = "scalar")]
    pub specific_reboiler_duty: AvailableEnergy,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

/// `SimpleAmineRegenerator.mapHeatType`: trimmed uppercase prefix MEA, DEA, AMDEA, else MDEA.
fn heat_family(amine_type: &str) -> &'static str {
    let upper = amine_type.trim().to_ascii_uppercase();
    if upper.starts_with("MEA") {
        "mea"
    } else if upper.starts_with("DEA") {
        "dea"
    } else if upper.starts_with("AMDEA") {
        "amdea"
    } else {
        "mdea"
    }
}

/// The simple amine regenerator: stripping, outlets and the reboiler-duty split.
///
/// # Errors
/// `InvalidInput` for a mismatched component and composition length, a non-finite
/// input, a non-positive flow, pressure or absolute temperature, or a refused state;
/// whatever the databank, the PR flash or the composed CO2 heat model refuses.
#[allow(clippy::too_many_arguments)] // one parameter per declared input
pub fn simple_amine_regenerator(
    rich_amine_components: &[String],
    rich_amine_n: f64,
    rich_amine_z: &[f64],
    rich_amine_p: Pressure,
    rich_amine_t: ThermodynamicTemperature,
    amine_type: Option<&str>,
    amine_concentration_wt_pct: Option<f64>,
    lean_loading_target: Option<f64>,
    regeneration_efficiency: Option<f64>,
    reboiler_temperature: Option<ThermodynamicTemperature>,
    condenser_temperature: Option<ThermodynamicTemperature>,
    stripping_steam_mol_ratio: Option<f64>,
) -> Result<SimpleAmineRegeneratorResult> {
    let spec = &model_gen::SIMPLE_AMINE_REGENERATOR_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "rich_amine_n" => Some(rich_amine_n),
            "rich_amine_p" => Some(rich_amine_p.value),
            "rich_amine_t" => Some(rich_amine_t.value),
            "reboiler_temperature" => reboiler_temperature.map(|value| value.value),
            "condenser_temperature" => condenser_temperature.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    for (name, value) in [
        ("rich_amine_n", Some(rich_amine_n)),
        ("rich_amine_p", Some(rich_amine_p.value)),
        ("rich_amine_t", Some(rich_amine_t.value)),
        ("amine_concentration_wt_pct", amine_concentration_wt_pct),
        ("lean_loading_target", lean_loading_target),
        ("regeneration_efficiency", regeneration_efficiency),
        (
            "reboiler_temperature",
            reboiler_temperature.map(|value| value.value),
        ),
        (
            "condenser_temperature",
            condenser_temperature.map(|value| value.value),
        ),
        ("stripping_steam_mol_ratio", stripping_steam_mol_ratio),
    ] {
        if let Some(value) = value {
            require_finite(name, value)?;
        }
    }

    let rich = collect_stream(
        rich_amine_components,
        Some(rich_amine_n),
        Some(rich_amine_z),
        Some(rich_amine_p),
        Some(rich_amine_t),
        "rich_amine",
    )?
    .ok_or_else(|| {
        AzothError::invalid_input(
            "rich_amine_components",
            "a regenerator needs its rich amine stream",
        )
    })?;

    let amine_type = amine_type.unwrap_or("MDEA");
    let concentration = clamp(
        amine_concentration_wt_pct.unwrap_or(DEFAULT_CONCENTRATION_WT_PCT),
        10.0,
        60.0,
    );
    let lean_target = lean_loading_target
        .unwrap_or(DEFAULT_LEAN_LOADING_TARGET)
        .max(0.0);
    let efficiency = clamp(
        regeneration_efficiency.unwrap_or(DEFAULT_REGENERATION_EFFICIENCY),
        0.0,
        1.0,
    );
    let reboiler = reboiler_temperature.unwrap_or_else(|| kelvins(DEFAULT_REBOILER_TEMPERATURE_K));
    let condenser =
        condenser_temperature.unwrap_or_else(|| kelvins(DEFAULT_CONDENSER_TEMPERATURE_K));
    let stripping_ratio = stripping_steam_mol_ratio
        .unwrap_or(DEFAULT_STRIPPING_STEAM_MOL_RATIO)
        .max(0.0);

    let flows = component_flows(&rich);
    let amine_moles: f64 = rich
        .components
        .iter()
        .enumerate()
        .filter(|(_, name)| is_amine_component(name))
        .map(|(index, _)| flows[index])
        .sum();
    let co2_index = find_component(&rich.components, "co2");
    let h2s_index = find_component(&rich.components, "h2s");
    let co2_moles = co2_index.map_or(0.0, |index| flows[index]);
    let h2s_moles = h2s_index.map_or(0.0, |index| flows[index]);

    let co2_to_strip = if amine_moles > 0.0 && co2_moles > 0.0 {
        let target_moles = lean_target * amine_moles;
        (co2_moles - target_moles).max(0.0) * efficiency
    } else {
        0.0
    };
    let h2s_to_strip = h2s_moles * efficiency;

    let rich_loading = if amine_moles > 0.0 {
        co2_moles / amine_moles
    } else {
        0.0
    };
    let lean_loading = if amine_moles > 0.0 {
        (co2_moles - co2_to_strip) / amine_moles
    } else {
        0.0
    };

    let mut lean_flows = flows.clone();
    if let Some(index) = co2_index {
        if co2_to_strip > 0.0 {
            lean_flows[index] = (lean_flows[index] - co2_to_strip).max(0.0);
        }
    }
    if let Some(index) = h2s_index {
        if h2s_to_strip > 0.0 {
            lean_flows[index] = (lean_flows[index] - h2s_to_strip).max(0.0);
        }
    }
    let (lean_n, lean_z) = normalise(&lean_flows).ok_or_else(|| {
        AzothError::invalid_input(
            "rich_amine_components",
            "the lean amine outlet would have no positive total moles",
        )
    })?;
    let lean_stream = flash_outlet(&rich.components, &lean_z, lean_n, rich.p, reboiler)?
        .ok_or_else(|| {
            AzothError::invalid_input(
                "rich_amine_components",
                "the lean amine outlet would have no positive total moles",
            )
        })?;

    let mut acid_flows = vec![0.0; rich.components.len()];
    if let Some(index) = co2_index {
        if co2_to_strip > 0.0 {
            acid_flows[index] = co2_to_strip;
        }
    }
    if let Some(index) = h2s_index {
        if h2s_to_strip > 0.0 {
            acid_flows[index] = h2s_to_strip;
        }
    }
    if let Some(index) = find_component(&rich.components, "water") {
        if co2_to_strip > 0.0 {
            acid_flows[index] = co2_to_strip * OVERHEAD_WATER_MOL_RATIO;
        }
    }
    let acid = match normalise(&acid_flows) {
        Some((n, z)) => flash_outlet(&rich.components, &z, n, rich.p, condenser)?
            .map(|stream| (stream.n, stream.z, stream.p, stream.t, stream.h)),
        None => None,
    };

    let (
        desorption_duty_value,
        sensible_duty_value,
        stripping_duty_value,
        reboiler_duty_value,
        specific_duty_value,
    ) = if co2_to_strip > 0.0 {
        let co2_strip_mol_per_s = co2_to_strip;
        let heat = azoth_eos::amine_co2_heat_of_absorption(
            heat_family(amine_type),
            concentration / 100.0,
            lean_target.max(rich_loading),
            reboiler,
        )?;
        let desorption = heat.heat.value.abs() * co2_strip_mol_per_s;
        let mass_flow_kg_per_s = mass_flow(&rich.components, &rich.z, rich.n)?;
        let delta_t = reboiler.value - rich.t.value;
        let sensible = if delta_t > 0.0 && mass_flow_kg_per_s > 0.0 {
            mass_flow_kg_per_s * AMINE_CP_J_PER_KG_K * delta_t
        } else {
            0.0
        };
        let stripping = stripping_ratio * WATER_LATENT_HEAT_J_PER_MOL * co2_strip_mol_per_s;
        let total = desorption + sensible + stripping;
        let co2_mass_rate = co2_strip_mol_per_s * CO2_MOLAR_MASS_KG_PER_MOL;
        let specific = if co2_mass_rate > 0.0 {
            total / co2_mass_rate
        } else {
            0.0
        };
        (desorption, sensible, stripping, total, specific)
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    };

    Ok(SimpleAmineRegeneratorResult {
        rich_loading,
        lean_loading,
        lean_amine_n: lean_stream.n,
        lean_amine_z: lean_stream.z,
        lean_amine_p: lean_stream.p,
        lean_amine_t: lean_stream.t,
        lean_amine_h: lean_stream.h,
        acid_gas_n: acid.as_ref().map(|value| value.0),
        acid_gas_z: acid.as_ref().map(|value| value.1.clone()),
        acid_gas_p: acid.as_ref().map(|value| value.2),
        acid_gas_t: acid.as_ref().map(|value| value.3),
        acid_gas_h: acid.as_ref().map(|value| value.4),
        desorption_duty: watts(desorption_duty_value),
        sensible_duty: watts(sensible_duty_value),
        stripping_duty: watts(stripping_duty_value),
        reboiler_duty: watts(reboiler_duty_value),
        specific_reboiler_duty: joules_per_kilogram(specific_duty_value),
        warnings,
    })
}
