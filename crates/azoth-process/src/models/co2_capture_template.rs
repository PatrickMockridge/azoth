//! `process.co2_capture_template` - NeqSim's CO2CaptureTemplate screening surface.
//!
//! Spec: `specs/models/process/co2_capture_template.toml`. The template's four-row amine
//! table and its applicability, circulation, specific-duty and amine-loss estimates are
//! carried; its flowsheet constructor is a composition surface recorded in assumptions.

use azoth_core::units::{
    AvailableEnergy, MassDensity, MassRate, ThermodynamicTemperature, joules_per_kilogram, kelvins,
    kilograms_per_cubic_meter, kilograms_per_second,
};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::amine_treating::require_finite;
use crate::executor::json::{optional_scalar, scalar, warnings as wire_warnings};
use crate::model_gen;

/// Class `DEFAULT_LEAN_LOADING`.
const DEFAULT_LEAN_LOADING: f64 = 0.20;
/// Class `estimateAmineCirculationRate` initial CO2 fraction.
const DEFAULT_CO2_FRACTION: f64 = 0.15;
/// Class `estimateAmineCirculationRate` rich-loading multiplier.
const RICH_LOADING_FRACTION: f64 = 0.9;
/// Class `estimateAmineCirculationRate` MEA molecular weight.
const MEA_MOLECULAR_WEIGHT: f64 = 61.0;
/// Class `estimateAmineCirculationRate` DEA molecular weight.
const DEA_MOLECULAR_WEIGHT: f64 = 105.0;
/// Class `estimateAmineCirculationRate` default (MDEA/MDEA+PZ) molecular weight.
const MDEA_MOLECULAR_WEIGHT: f64 = 119.0;
/// Class `estimateAmineCirculationRate` CO2 molecular weight.
const CO2_MOLECULAR_WEIGHT: f64 = 44.0;
/// Class `calculateSpecificReboilerDuty` denominator floor.
const LOADING_FLOOR: f64 = 0.1;
/// One million cubic feet in cubic metres.
const CUBIC_METERS_PER_MMSCF: f64 = 28316.846592;
/// Class GJ/tonne CO2 to SI J/kg.
const J_PER_GJ_PER_TONNE: f64 = 1_000_000.0;
/// Seconds per hour for the class's kg/hr flow unit.
pub(crate) const SECONDS_PER_HOUR: f64 = 3600.0;
/// Celsius to kelvin offset.
pub(crate) const KELVIN_OFFSET: f64 = 273.15;

/// One row of the class's `AmineType` table.
pub(crate) struct AmineRow {
    pub(crate) name: &'static str,
    pub(crate) typical_concentration: f64,
    pub(crate) reboiler_temperature_c: f64,
    pub(crate) max_rich_loading: f64,
    base_duty_gj_per_tonne: f64,
    pub(crate) amine_molecular_weight: f64,
    amine_loss_kg_per_mmscf: f64,
}

const MEA: AmineRow = AmineRow {
    name: "MEA",
    typical_concentration: 0.30,
    reboiler_temperature_c: 118.0,
    max_rich_loading: 0.45,
    base_duty_gj_per_tonne: 3.8,
    amine_molecular_weight: MEA_MOLECULAR_WEIGHT,
    amine_loss_kg_per_mmscf: 1.8,
};
const DEA: AmineRow = AmineRow {
    name: "DEA",
    typical_concentration: 0.35,
    reboiler_temperature_c: 115.0,
    max_rich_loading: 0.50,
    base_duty_gj_per_tonne: 3.2,
    amine_molecular_weight: DEA_MOLECULAR_WEIGHT,
    amine_loss_kg_per_mmscf: 1.5,
};
const MDEA: AmineRow = AmineRow {
    name: "MDEA",
    typical_concentration: 0.45,
    reboiler_temperature_c: 120.0,
    max_rich_loading: 0.55,
    base_duty_gj_per_tonne: 2.8,
    amine_molecular_weight: MDEA_MOLECULAR_WEIGHT,
    amine_loss_kg_per_mmscf: 1.3,
};
const MDEA_PZ: AmineRow = AmineRow {
    name: "MDEA+PZ",
    typical_concentration: 0.40,
    reboiler_temperature_c: 118.0,
    max_rich_loading: 0.60,
    base_duty_gj_per_tonne: 2.5,
    amine_molecular_weight: MDEA_MOLECULAR_WEIGHT,
    amine_loss_kg_per_mmscf: 1.3,
};

/// `CO2CaptureTemplate.parseAmineType`: trim, uppercase, exact display name, else MDEA.
pub(crate) fn parse_amine_type(amine_type: Option<&str>) -> &'static AmineRow {
    let upper = amine_type.unwrap_or("MDEA").trim().to_ascii_uppercase();
    match upper.as_str() {
        "MEA" => &MEA,
        "DEA" => &DEA,
        "MDEA+PZ" => &MDEA_PZ,
        _ => &MDEA,
    }
}

/// The class's lowercased CO2 name test.
fn is_co2_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "co2" || lower.contains("carbon dioxide")
}

/// The first CO2-like feed component's fraction and whether one matched.
pub(crate) fn co2_fraction(components: &[String], z: &[f64]) -> (f64, bool) {
    match components.iter().position(|name| is_co2_name(name)) {
        Some(index) => (z[index], true),
        None => (DEFAULT_CO2_FRACTION, false),
    }
}

/// `estimateAmineCirculationRate`, in the class's kg/hr.
pub(crate) fn estimate_circulation_kg_per_hr(
    row: &AmineRow,
    co2_fraction: f64,
    gas_flow_kg_per_hr: f64,
    amine_concentration: f64,
    removal_target: f64,
) -> f64 {
    let rich_loading = RICH_LOADING_FRACTION * row.max_rich_loading;
    let delta_loading = rich_loading - DEFAULT_LEAN_LOADING;
    let mol_amine_per_mol_co2 = 1.0 / delta_loading;
    let co2_removed = gas_flow_kg_per_hr * co2_fraction * removal_target;
    let mol_co2 = co2_removed / CO2_MOLECULAR_WEIGHT;
    let mol_amine = mol_co2 * mol_amine_per_mol_co2;
    let pure_amine_rate = mol_amine * row.amine_molecular_weight;
    pure_amine_rate / amine_concentration
}

/// Result of `process.co2_capture_template`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Co2CaptureTemplateResult {
    /// Resolved amine display name.
    pub amine_name: String,
    /// Selected row's typical amine mass fraction.
    pub typical_concentration: f64,
    /// Selected row's recommended reboiler temperature, K.
    #[serde(serialize_with = "scalar")]
    pub reboiler_temperature: ThermodynamicTemperature,
    /// Selected row's maximum rich loading.
    pub max_rich_loading: f64,
    /// Amine loss for the selected row, kg/m**3.
    #[serde(serialize_with = "scalar")]
    pub amine_loss: MassDensity,
    /// Whether the feed names a CO2-like component.
    pub is_applicable: bool,
    /// First CO2-like feed component's mole fraction, or 0.15; present with the feed.
    pub co2_fraction: Option<f64>,
    /// Estimated amine circulation rate, kg/s; present with the circulation group.
    #[serde(serialize_with = "optional_scalar")]
    pub amine_circulation_rate: Option<MassRate>,
    /// Specific reboiler duty, J/kg CO2; present with the duty pair.
    #[serde(serialize_with = "optional_scalar")]
    pub specific_reboiler_duty: Option<AvailableEnergy>,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

/// The CO2 capture template's solvent table and screening estimates.
///
/// # Errors
/// `InvalidInput` for partial groups, a non-finite number, a mismatched or invalid
/// composition, a non-positive amine mass fraction, or a refused state.
#[allow(clippy::too_many_arguments)] // one parameter per declared input
pub fn co2_capture_template(
    amine_type: Option<&str>,
    feed_components: &[String],
    feed_z: Option<&[f64]>,
    gas_flow_rate: Option<MassRate>,
    amine_mass_fraction: Option<f64>,
    co2_removal_target: Option<f64>,
    rich_loading: Option<f64>,
    lean_loading: Option<f64>,
) -> Result<Co2CaptureTemplateResult> {
    let spec = &model_gen::CO2_CAPTURE_TEMPLATE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "amine_mass_fraction" => amine_mass_fraction,
            _ => None,
        },
        &mut warnings,
    )?;

    for (name, value) in [
        ("gas_flow_rate", gas_flow_rate.map(|value| value.value)),
        ("amine_mass_fraction", amine_mass_fraction),
        ("co2_removal_target", co2_removal_target),
        ("rich_loading", rich_loading),
        ("lean_loading", lean_loading),
    ] {
        if let Some(value) = value {
            require_finite(name, value)?;
        }
    }

    let row = parse_amine_type(amine_type);

    let feed_present = !feed_components.is_empty() || feed_z.is_some();
    let (co2_fraction, is_applicable) = if feed_present {
        if feed_components.is_empty() {
            return Err(AzothError::invalid_input(
                "feed_components",
                "a feed needs its component list",
            ));
        }
        let z = feed_z.ok_or_else(|| {
            AzothError::invalid_input("feed_z", "a feed needs its composition vector")
        })?;
        if z.len() != feed_components.len() {
            return Err(AzothError::invalid_input(
                "feed_z",
                format!(
                    "the composition has {} entries against {} components",
                    z.len(),
                    feed_components.len()
                ),
            ));
        }
        let mut total = 0.0;
        for (index, value) in z.iter().enumerate() {
            require_finite(format!("feed_z[{index}]"), *value)?;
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
        let (fraction, applicable) = co2_fraction(feed_components, z);
        (Some(fraction), applicable)
    } else {
        (None, false)
    };

    let circulation_any =
        gas_flow_rate.is_some() || amine_mass_fraction.is_some() || co2_removal_target.is_some();
    let amine_circulation_rate = if circulation_any {
        let gas_flow = gas_flow_rate.ok_or_else(|| {
            AzothError::invalid_input("gas_flow_rate", "the circulation group needs its gas flow")
        })?;
        let concentration = amine_mass_fraction.ok_or_else(|| {
            AzothError::invalid_input(
                "amine_mass_fraction",
                "the circulation group needs the amine mass fraction",
            )
        })?;
        let target = co2_removal_target.ok_or_else(|| {
            AzothError::invalid_input(
                "co2_removal_target",
                "the circulation group needs the CO2 removal target",
            )
        })?;
        let fraction = co2_fraction.ok_or_else(|| {
            AzothError::invalid_input(
                "feed_components",
                "the circulation group needs the feed components and z",
            )
        })?;
        if concentration <= 0.0 {
            return Err(AzothError::invalid_input(
                "amine_mass_fraction",
                "the class divides by the amine mass fraction unguarded",
            ));
        }
        let gas_flow_kg_per_hr = gas_flow.value * SECONDS_PER_HOUR;
        let circulation_kg_per_hr = estimate_circulation_kg_per_hr(
            row,
            fraction,
            gas_flow_kg_per_hr,
            concentration,
            target,
        );
        Some(kilograms_per_second(
            circulation_kg_per_hr / SECONDS_PER_HOUR,
        ))
    } else {
        None
    };

    let duty_any = rich_loading.is_some() || lean_loading.is_some();
    let specific_reboiler_duty = if duty_any {
        let rich = rich_loading.ok_or_else(|| {
            AzothError::invalid_input("rich_loading", "the duty pair needs its rich loading")
        })?;
        let lean = lean_loading.ok_or_else(|| {
            AzothError::invalid_input("lean_loading", "the duty pair needs its lean loading")
        })?;
        let delta_loading = rich - lean;
        let normal_delta = row.max_rich_loading - DEFAULT_LEAN_LOADING;
        let loading_factor = normal_delta / delta_loading.max(LOADING_FLOOR);
        let class_duty = row.base_duty_gj_per_tonne * loading_factor;
        Some(joules_per_kilogram(class_duty * J_PER_GJ_PER_TONNE))
    } else {
        None
    };

    Ok(Co2CaptureTemplateResult {
        amine_name: row.name.to_string(),
        typical_concentration: row.typical_concentration,
        reboiler_temperature: kelvins(row.reboiler_temperature_c + KELVIN_OFFSET),
        max_rich_loading: row.max_rich_loading,
        amine_loss: kilograms_per_cubic_meter(row.amine_loss_kg_per_mmscf / CUBIC_METERS_PER_MMSCF),
        is_applicable,
        co2_fraction,
        amine_circulation_rate,
        specific_reboiler_duty,
        warnings,
    })
}
