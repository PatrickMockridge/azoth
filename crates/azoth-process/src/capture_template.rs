//! The typed `CO2CaptureTemplate.create` flowsheet plan.
//!
//! `create` composes ten NeqSim units: two boundary streams and eight pieces of equipment.
//! This module turns a basis into the declared [`Flowsheet`] those stream states and
//! connections describe, reusing the amine table and circulation estimate of
//! `process.co2_capture_template`. The source arithmetic is `CO2CaptureTemplate.java` at pin
//! `588eeac33876026318887e4ef4a5697e0cfe9a80`; the capture is
//! `validation/neqsim/captures/co2_capture_template_create_probe.tsv`.
//!
//! The plan is data. Preflight validates it against the embedded palette and reports the
//! `SimpleTEGAbsorber` contactor as unimplemented, so the plan is not runnable until that
//! separate unit operation is ported.

use std::collections::BTreeMap;

use azoth_core::units::{MassRate, Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result};
use serde::Serialize;

use crate::check::{Diagnostic, Severity, validate};
use crate::executor::{UNRUNNABLE, kernel_for};
use crate::flowsheet::{Connection, Flowsheet, Input, Instance};
use crate::load::load_palette_text;
use crate::models::co2_capture_template::{
    KELVIN_OFFSET, SECONDS_PER_HOUR, co2_fraction, estimate_circulation_kg_per_hr, parse_amine_type,
};
use crate::palette_gen::PALETTE;
use crate::unit_op::UnitOpSpec;

const DEFAULT_FEED_PRESSURE_BARA: f64 = 1.5;
const DEFAULT_FEED_TEMPERATURE_K: f64 = 40.0 + KELVIN_OFFSET;
const DEFAULT_FEED_FLOW_KG_PER_HR: f64 = 100_000.0;
const DEFAULT_LEAN_AMINE_TEMPERATURE_K: f64 = 40.0 + KELVIN_OFFSET;
const DEFAULT_CO2_REMOVAL_TARGET: f64 = 0.90;
const DEFAULT_ABSORBER_STAGES: u32 = 20;
const FLASH_PRESSURE_BARA: f64 = 3.0;
const PUMP_PRESSURE_RISE_BARA: f64 = 1.0;
const REBOILER_APPROACH_K: f64 = 15.0;
const PUMP_ISENTROPIC_EFFICIENCY: f64 = 1.0;
const SOLVENT_CO2_AMOUNT: f64 = 0.001;
const PIPERAZINE_AMOUNT: f64 = 0.05;
const LOWER_PRESSURE_PA_PER_BARA: f64 = 1.0e5;

/// The subset of NeqSim's `ProcessBasis` that `CO2CaptureTemplate.create` reads.
#[derive(Debug, Clone, Default)]
pub struct Co2CaptureBasis {
    /// Flue-gas component names, in `SystemInterface` order.
    pub feed_components: Vec<String>,
    /// Flue-gas composition, one entry per component.
    pub feed_z: Vec<f64>,
    /// Feed pressure; absent or non-positive takes the class's 1.5 bara.
    pub feed_pressure: Option<Pressure>,
    /// Feed temperature; absent or non-positive takes the class's 313.15 K.
    pub feed_temperature: Option<ThermodynamicTemperature>,
    /// Feed mass flow; absent or non-positive takes the class's 100000 kg/hr.
    pub feed_flow_rate: Option<MassRate>,
    /// Amine display name matched by trimmed uppercase (`MEA`, `DEA`, `MDEA`, `MDEA+PZ`).
    pub amine_type: Option<String>,
    /// Amine mass fraction; absent takes the selected amine row's typical value.
    pub amine_concentration: Option<f64>,
    /// Reboiler temperature; absent takes the selected row's Celsius value plus 273.15.
    pub reboiler_temperature: Option<ThermodynamicTemperature>,
    /// Lean-amine temperature; absent takes the class's 40 C (313.15 K).
    pub lean_amine_temperature: Option<ThermodynamicTemperature>,
    /// CO2 removal target; absent takes 0.90.
    pub co2_removal_target: Option<f64>,
    /// Absorber stages; absent takes 20.
    pub absorber_stages: Option<u32>,
}

/// One instance whose palette entry has no kernel in this build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnimplementedUnit {
    pub instance: String,
    pub unit: String,
    pub neqsim_class: String,
    pub reason: String,
}

/// What validation and kernel availability say about a flowsheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlanPreflight {
    pub valid: bool,
    pub runnable: bool,
    pub diagnostics: Vec<String>,
    pub unimplemented: Vec<UnimplementedUnit>,
}

/// A built CO2 capture flowsheet and its preflight.
#[derive(Debug, Clone, PartialEq)]
pub struct Co2CapturePlan {
    pub flowsheet: Flowsheet,
    pub preflight: PlanPreflight,
}

impl Co2CapturePlan {
    /// The canonical TOML serialisation of the declared flowsheet.
    ///
    /// # Errors
    /// Whatever [`Flowsheet::to_toml`] refuses.
    pub fn to_toml(&self) -> Result<String> {
        self.flowsheet.to_toml()
    }

    /// The plan as the wire document the CLI and Python read: the TOML plus its preflight.
    ///
    /// # Errors
    /// Whatever [`Flowsheet::to_toml`] refuses, or a JSON encoding failure.
    pub fn to_json(&self) -> Result<String> {
        #[derive(Serialize)]
        struct Wire<'a> {
            flowsheet_id: &'a str,
            flowsheet_name: &'a str,
            toml: String,
            preflight: &'a PlanPreflight,
        }
        let toml = self.to_toml()?;
        serde_json::to_string(&Wire {
            flowsheet_id: &self.flowsheet.id,
            flowsheet_name: &self.flowsheet.name,
            toml,
            preflight: &self.preflight,
        })
        .map_err(|error| AzothError::invalid_input("plan", error.to_string()))
    }
}

/// Validate a flowsheet and check every instance against the kernel table.
#[must_use]
pub fn preflight(flowsheet: &Flowsheet, palette: &[UnitOpSpec]) -> PlanPreflight {
    let diagnostics: Vec<Diagnostic> = validate(flowsheet, palette);
    let valid = !diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity() == Severity::Error);
    let mut unimplemented = Vec::new();
    for instance in &flowsheet.instances {
        if kernel_for(&instance.unit).is_ok() {
            continue;
        }
        let Some(spec) = palette.iter().find(|spec| spec.id == instance.unit) else {
            continue;
        };
        let neqsim_class = spec.unported.as_ref().map_or_else(
            || {
                spec.source
                    .as_ref()
                    .and_then(|source| source.standard.rsplit('/').next())
                    .map(|name| name.trim_end_matches(".java").to_string())
                    .unwrap_or_else(|| "unimplemented".to_string())
            },
            |entry| entry.class.clone(),
        );
        let reason = UNRUNNABLE
            .iter()
            .find(|(id, _)| *id == instance.unit)
            .map_or_else(
                || format!("`{}` has no kernel in this build", instance.unit),
                |(_, reason)| (*reason).to_string(),
            );
        unimplemented.push(UnimplementedUnit {
            instance: instance.id.clone(),
            unit: instance.unit.clone(),
            neqsim_class,
            reason,
        });
    }
    PlanPreflight {
        valid,
        runnable: valid && unimplemented.is_empty(),
        diagnostics: diagnostics
            .iter()
            .map(|diagnostic| format!("{diagnostic:?}"))
            .collect(),
        unimplemented,
    }
}

fn component_molar_mass(name: &str) -> Result<f64> {
    let entry = azoth_eos::databank::entry(name, None)?;
    entry.molar_mass.ok_or_else(|| {
        AzothError::property_unavailable(
            name.to_string(),
            "molar_mass",
            "the component carries no molar mass",
        )
    })
}

fn general_molar_mass(components: &[String], z: &[f64]) -> Result<f64> {
    let mut total = 0.0;
    for (name, fraction) in components.iter().zip(z) {
        total += fraction * component_molar_mass(name)?;
    }
    if !total.is_finite() || total <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            "the mixture has no positive finite molar mass",
        ));
    }
    Ok(total)
}

fn normalise_composition(components: &[String], z: &[f64]) -> Result<Vec<f64>> {
    if components.is_empty() {
        return Err(AzothError::invalid_input(
            "feed_components",
            "a feed needs its component list",
        ));
    }
    if z.len() != components.len() {
        return Err(AzothError::invalid_input(
            "feed_z",
            format!(
                "the composition has {} entries against {} components",
                z.len(),
                components.len()
            ),
        ));
    }
    let mut total = 0.0;
    for (index, value) in z.iter().enumerate() {
        if !value.is_finite() {
            return Err(AzothError::invalid_input(
                format!("feed_z[{index}]"),
                "a non-finite value is not a mole fraction",
            ));
        }
        if *value < 0.0 {
            return Err(AzothError::invalid_input(
                format!("feed_z[{index}]"),
                "a mole fraction is not negative",
            ));
        }
        total += *value;
    }
    if total <= 0.0 || !total.is_finite() {
        return Err(AzothError::invalid_input(
            "feed_z",
            "the composition sums to no positive finite amount",
        ));
    }
    Ok(z.iter().map(|value| value / total).collect())
}

fn resolved_pressure(value: Option<Pressure>) -> Result<Pressure> {
    let Some(pressure) = value else {
        return Ok(pascals(
            DEFAULT_FEED_PRESSURE_BARA * LOWER_PRESSURE_PA_PER_BARA,
        ));
    };
    if !pressure.value.is_finite() {
        return Err(AzothError::invalid_input(
            "feed_pressure",
            "a non-finite pressure is not a number this builder publishes",
        ));
    }
    if pressure.value <= 0.0 {
        return Ok(pascals(
            DEFAULT_FEED_PRESSURE_BARA * LOWER_PRESSURE_PA_PER_BARA,
        ));
    }
    Ok(pressure)
}

fn resolved_feed_temperature(
    value: Option<ThermodynamicTemperature>,
) -> Result<ThermodynamicTemperature> {
    let Some(temperature) = value else {
        return Ok(kelvins(DEFAULT_FEED_TEMPERATURE_K));
    };
    if !temperature.value.is_finite() {
        return Err(AzothError::invalid_input(
            "feed_temperature",
            "a non-finite temperature is not a number this builder publishes",
        ));
    }
    if temperature.value <= 0.0 {
        return Ok(kelvins(DEFAULT_FEED_TEMPERATURE_K));
    }
    Ok(temperature)
}

fn resolved_feed_flow(value: Option<MassRate>) -> Result<MassRate> {
    let Some(flow) = value else {
        return Ok(azoth_core::units::kilograms_per_second(
            DEFAULT_FEED_FLOW_KG_PER_HR / SECONDS_PER_HOUR,
        ));
    };
    if !flow.value.is_finite() {
        return Err(AzothError::invalid_input(
            "feed_flow_rate",
            "a non-finite flow is not a number this builder publishes",
        ));
    }
    if flow.value <= 0.0 {
        return Ok(azoth_core::units::kilograms_per_second(
            DEFAULT_FEED_FLOW_KG_PER_HR / SECONDS_PER_HOUR,
        ));
    }
    Ok(flow)
}

fn positive_temperature(
    name: &str,
    value: Option<ThermodynamicTemperature>,
    fallback: f64,
) -> Result<ThermodynamicTemperature> {
    let Some(temperature) = value else {
        return Ok(kelvins(fallback));
    };
    if !temperature.value.is_finite() || temperature.value <= 0.0 {
        return Err(AzothError::invalid_input(
            name,
            "a temperature must be positive and finite in kelvin",
        ));
    }
    Ok(temperature)
}

fn solvent_components(row_name: &str, concentration: f64) -> Result<(Vec<String>, Vec<f64>)> {
    let mut amounts: Vec<(&str, f64)> = Vec::new();
    match row_name {
        "MEA" => amounts.push(("MEA", concentration)),
        "DEA" => amounts.push(("DEA", concentration)),
        "MDEA" => amounts.push(("MDEA", concentration)),
        "MDEA+PZ" => {
            amounts.push(("MDEA", concentration));
            amounts.push(("piperazine", PIPERAZINE_AMOUNT));
        }
        other => {
            return Err(AzothError::invalid_input(
                "amine_type",
                format!("`{other}` has no solvent composition"),
            ));
        }
    }
    amounts.push(("water", 1.0 - concentration));
    amounts.push(("CO2", SOLVENT_CO2_AMOUNT));
    let total: f64 = amounts.iter().map(|(_, amount)| *amount).sum();
    if !total.is_finite() || total <= 0.0 {
        return Err(AzothError::invalid_input(
            "amine_concentration",
            "the solvent inventory sums to no positive finite amount",
        ));
    }
    let components: Vec<String> = amounts
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    let z: Vec<f64> = amounts.iter().map(|(_, amount)| amount / total).collect();
    Ok((components, z))
}

fn parameter_map(entries: Vec<(&str, toml::Value)>) -> BTreeMap<String, toml::Value> {
    entries
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// Build the declared flowsheet plan for `CO2CaptureTemplate.create`.
///
/// # Errors
/// `InvalidInput` for a feed or basis the plan cannot represent: an empty or mismatched
/// composition, a non-finite or negative value, an amine mass fraction outside `(0, 1]`,
/// a non-positive temperature or stage count, a component the databank does not resolve,
/// or a basis value the class itself would divide by zero on.
pub fn co2_capture_template_plan(basis: &Co2CaptureBasis) -> Result<Co2CapturePlan> {
    let feed_z = normalise_composition(&basis.feed_components, &basis.feed_z)?;
    let feed_pressure = resolved_pressure(basis.feed_pressure)?;
    let feed_temperature = resolved_feed_temperature(basis.feed_temperature)?;
    let feed_flow = resolved_feed_flow(basis.feed_flow_rate)?;
    let row = parse_amine_type(basis.amine_type.as_deref());
    let concentration = basis
        .amine_concentration
        .unwrap_or(row.typical_concentration);
    if !concentration.is_finite() || concentration <= 0.0 || concentration > 1.0 {
        return Err(AzothError::invalid_input(
            "amine_concentration",
            "the amine mass fraction must be positive, at most 1, and finite",
        ));
    }
    let reboiler_temperature = positive_temperature(
        "reboiler_temperature",
        basis.reboiler_temperature,
        row.reboiler_temperature_c + KELVIN_OFFSET,
    )?;
    let lean_temperature = positive_temperature(
        "lean_amine_temperature",
        basis.lean_amine_temperature,
        DEFAULT_LEAN_AMINE_TEMPERATURE_K,
    )?;
    let removal_target = basis
        .co2_removal_target
        .unwrap_or(DEFAULT_CO2_REMOVAL_TARGET);
    if !removal_target.is_finite() {
        return Err(AzothError::invalid_input(
            "co2_removal_target",
            "a non-finite target is not a number this builder publishes",
        ));
    }
    let stages = basis.absorber_stages.unwrap_or(DEFAULT_ABSORBER_STAGES);
    if stages == 0 {
        return Err(AzothError::invalid_input(
            "absorber_stages",
            "an absorber needs at least one stage",
        ));
    }

    let feed_molar_mass = general_molar_mass(&basis.feed_components, &feed_z)?;
    let feed_n = feed_flow.value / feed_molar_mass;

    let (fraction, _) = co2_fraction(&basis.feed_components, &feed_z);
    let circulation_kg_per_hr = estimate_circulation_kg_per_hr(
        row,
        fraction,
        feed_flow.value * SECONDS_PER_HOUR,
        concentration,
        removal_target,
    );
    let solvent_components = solvent_components(row.name, concentration)?;
    let solvent_molar_mass = general_molar_mass(&solvent_components.0, &solvent_components.1)?;
    let solvent_n = (circulation_kg_per_hr / SECONDS_PER_HOUR) / solvent_molar_mass;

    let feed_gas = Input {
        name: "feed_gas".to_string(),
        components: basis.feed_components.clone(),
        n: feed_n,
        z: feed_z,
        p: feed_pressure.value,
        t: feed_temperature.value,
    };
    let lean_amine = Input {
        name: "lean_amine".to_string(),
        components: solvent_components.0,
        n: solvent_n,
        z: solvent_components.1,
        p: feed_pressure.value,
        t: lean_temperature.value,
    };

    let bara = |value: f64| value * LOWER_PRESSURE_PA_PER_BARA;
    let flash_pressure = bara(FLASH_PRESSURE_BARA);
    let pump_pressure = feed_pressure.value + bara(PUMP_PRESSURE_RISE_BARA);
    let rich_heater_temperature = reboiler_temperature.value - REBOILER_APPROACH_K;
    if !rich_heater_temperature.is_finite() || rich_heater_temperature <= 0.0 {
        return Err(AzothError::invalid_input(
            "reboiler_temperature",
            "the 15 K approach leaves no positive rich-amine heater temperature",
        ));
    }
    let reboiler_temperature_k = reboiler_temperature.value;

    let instances = vec![
        Instance {
            id: "co2_absorber".to_string(),
            unit: "unit_ops.simple_teg_absorber".to_string(),
            parameters: parameter_map(vec![(
                "number_of_stages",
                toml::Value::Integer(i64::from(stages)),
            )]),
        },
        Instance {
            id: "rich_amine_valve".to_string(),
            unit: "unit_ops.throttling_valve".to_string(),
            parameters: parameter_map(vec![(
                "outlet_pressure",
                toml::Value::Float(flash_pressure),
            )]),
        },
        Instance {
            id: "rich_amine_flash_drum".to_string(),
            unit: "unit_ops.separator".to_string(),
            parameters: parameter_map(vec![
                ("pressure_drop", toml::Value::Float(0.0)),
                ("gas_in_liquid", toml::Value::Float(0.0)),
            ]),
        },
        Instance {
            id: "rich_amine_heater".to_string(),
            unit: "unit_ops.heater".to_string(),
            parameters: parameter_map(vec![(
                "outlet_temperature",
                toml::Value::Float(rich_heater_temperature),
            )]),
        },
        Instance {
            id: "regenerator_reboiler".to_string(),
            unit: "unit_ops.heater".to_string(),
            parameters: parameter_map(vec![(
                "outlet_temperature",
                toml::Value::Float(reboiler_temperature_k),
            )]),
        },
        Instance {
            id: "regenerator".to_string(),
            unit: "unit_ops.separator".to_string(),
            parameters: parameter_map(vec![
                ("pressure_drop", toml::Value::Float(0.0)),
                ("gas_in_liquid", toml::Value::Float(0.0)),
            ]),
        },
        Instance {
            id: "lean_amine_pump".to_string(),
            unit: "unit_ops.pump".to_string(),
            parameters: parameter_map(vec![
                ("outlet_pressure", toml::Value::Float(pump_pressure)),
                (
                    "isentropic_efficiency",
                    toml::Value::Float(PUMP_ISENTROPIC_EFFICIENCY),
                ),
            ]),
        },
        Instance {
            id: "lean_amine_cooler".to_string(),
            unit: "unit_ops.cooler".to_string(),
            parameters: parameter_map(vec![(
                "outlet_temperature",
                toml::Value::Float(lean_temperature.value),
            )]),
        },
    ];

    let flowsheet = Flowsheet {
        id: "flowsheets.co2_capture_template".to_string(),
        name: "Amine-Based CO2 Capture".to_string(),
        products: vec![
            "treated_gas".to_string(),
            "flash_gas".to_string(),
            "co2_product".to_string(),
            "cooled_lean_amine".to_string(),
        ],
        inputs: vec![feed_gas, lean_amine],
        instances,
        connections: vec![
            Connection::new("feed_gas", "co2_absorber.gas_in"),
            Connection::new("lean_amine", "co2_absorber.solvent_in"),
            Connection::new("co2_absorber.gas_out", "treated_gas"),
            Connection::new("co2_absorber.solvent_out", "rich_amine_valve.inlet"),
            Connection::new("rich_amine_valve.outlet", "rich_amine_flash_drum.feed"),
            Connection::new("rich_amine_flash_drum.vapour", "flash_gas"),
            Connection::new("rich_amine_flash_drum.liquid", "rich_amine_heater.inlet"),
            Connection::new("rich_amine_heater.outlet", "regenerator_reboiler.inlet"),
            Connection::new("regenerator_reboiler.outlet", "regenerator.feed"),
            Connection::new("regenerator.vapour", "co2_product"),
            Connection::new("regenerator.liquid", "lean_amine_pump.inlet"),
            Connection::new("lean_amine_pump.outlet", "lean_amine_cooler.inlet"),
            Connection::new("lean_amine_cooler.outlet", "cooled_lean_amine"),
        ],
        recycles: Vec::new(),
        instruments: Vec::new(),
        signals: Vec::new(),
        layout: None,
    };
    let palette =
        load_palette_text(PALETTE).map_err(|error| AzothError::invalid_input("palette", error))?;
    let preflight = preflight(&flowsheet, &palette);
    Ok(Co2CapturePlan {
        flowsheet,
        preflight,
    })
}
