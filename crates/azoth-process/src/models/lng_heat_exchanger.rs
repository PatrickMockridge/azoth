//! `process.lng_heat_exchanger` - the brazed aluminium LNG exchanger.
//!
//! Spec: `specs/models/process/lng_heat_exchanger.toml`. The arithmetic is
//! [`crate::kernels::lng_heat_exchanger`]; this module validates the recorded inputs,
//! converts the SI boundary to the class's Celsius and bara, and maps the outcome back.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use azoth_eos::Cubic;
use serde::Serialize;

use crate::executor::json::warnings as wire_warnings;
use crate::kernels::lng_heat_exchanger::{self as kernel, Cooldown, FinGeometry, Settings};
use crate::model_gen;

/// One inlet stream, as the spec's `LngStream` row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LngStream {
    /// `inlet_t`, K.
    pub inlet_t: f64,
    /// `inlet_p`, Pa.
    pub inlet_p: f64,
    /// `mass_flow`, kg/s.
    pub mass_flow: f64,
    /// `is_hot`; absent is the class's classification.
    pub is_hot: Option<bool>,
    /// `pressure_drop`, Pa.
    pub pressure_drop: Option<f64>,
    /// `outlet_t`, K; absent is an unknown.
    pub outlet_t: Option<f64>,
    /// Whether the stream carries fin geometry.
    pub fin_enabled: bool,
    /// `FinGeometry.finHeight`, m.
    pub fin_height: Option<f64>,
    /// `FinGeometry.finThickness`, m.
    pub fin_thickness: Option<f64>,
    /// `FinGeometry.finPitch`, m.
    pub fin_pitch: Option<f64>,
    /// `FinGeometry.stripLength`, m.
    pub strip_length: Option<f64>,
    /// `FinGeometry.plateThickness`, m.
    pub plate_thickness: Option<f64>,
    /// `FinGeometry.finConductivity`, W/(m K).
    pub fin_conductivity: Option<f64>,
    /// `FinGeometry.type`.
    pub fin_type: Option<String>,
}

/// One inlet stream's result row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LngStreamRow {
    /// The stream's input index.
    pub index: f64,
    /// The class's classification.
    pub is_hot: bool,
    /// The inlet temperature, K.
    pub inlet_t: f64,
    /// The solved or pinned outlet temperature, K.
    pub outlet_t: f64,
    /// The inlet pressure, Pa.
    pub inlet_p: f64,
    /// The stream's load, W.
    pub duty: f64,
    /// `getComputedStreamDP`, Pa.
    pub computed_dp: f64,
    /// The zone-average j factor.
    pub j_factor: f64,
    /// The zone-average f factor.
    pub f_factor: f64,
    /// `FinGeometry.getHydraulicDiameter()`, m.
    pub fin_hydraulic_diameter: Option<f64>,
    /// `FinGeometry.getSigma()`.
    pub fin_sigma: Option<f64>,
    /// `FinGeometry.getBeta()`, 1/m.
    pub fin_beta: Option<f64>,
}

/// One zone's result row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LngZoneRow {
    /// The zone index from the cold end.
    pub index: f64,
    /// The zone UA, W/K.
    pub ua: f64,
    /// The zone MITA, K.
    pub mita: f64,
    /// The zone exergy destruction, W.
    pub exergy_destruction: f64,
    /// The zone thermal gradient, K/m.
    pub thermal_gradient: f64,
    /// Whether a boundary in the zone is below -56.6 C.
    pub freeze_out_risk: bool,
}

/// One cool-down step.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LngTransientRow {
    /// `timeHours`.
    pub time: f64,
    /// `metalTempC`, K.
    pub metal_temperature: f64,
    /// `fluidOutTempC`, K.
    pub fluid_outlet_temperature: f64,
    /// `dutyKW`.
    pub duty: f64,
}

/// Result of `process.lng_heat_exchanger`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LngHeatExchangerResult {
    /// `getDuty`, W.
    pub duty: f64,
    /// `energyDiff`, W.
    pub energy_residual: f64,
    /// `pinch`, K.
    pub pinch: f64,
    /// `getSpecifiedTemperatureApproach`, K.
    pub specified_approach: f64,
    /// `getMaximumFeasibleApproach`, K; absent below two unknowns.
    pub maximum_feasible_approach: Option<f64>,
    /// `getUA`, W/K.
    pub ua: f64,
    /// `getOutTemperature`, K.
    pub outlet_temperatures: Vec<f64>,
    /// `getMITA`, K.
    pub mita: f64,
    /// `getMITAZoneIndex`.
    pub mita_zone_index: f64,
    /// The refined zone count.
    pub number_of_effective_zones: f64,
    /// `getUAPerZone`, W/K.
    pub ua_per_zone: Vec<f64>,
    /// `getMITAPerZone`, K.
    pub mita_per_zone: Vec<f64>,
    /// `getExergyDestructionPerZone`, W.
    pub exergy_destruction_per_zone: Vec<f64>,
    /// `getTotalExergyDestruction`, W.
    pub total_exergy_destruction: f64,
    /// `getSecondLawEfficiency`.
    pub second_law_efficiency: f64,
    /// `hasFreezeOutRisk`.
    pub has_freeze_out_risk: bool,
    /// `hasThermalStressWarning`.
    pub thermal_stress_warning: bool,
    /// `getThermalGradientPerZone`, K/m.
    pub thermal_gradient_per_zone: Vec<f64>,
    /// `getZoneTempProfileHotC`, K.
    pub zone_temperature_hot: Vec<f64>,
    /// `getZoneTempProfileColdC`, K.
    pub zone_temperature_cold: Vec<f64>,
    /// `getHotCompositeCurve`'s loads, W.
    pub hot_curve_duty: Vec<f64>,
    /// `getHotCompositeCurve`'s temperatures, K.
    pub hot_curve_temperature: Vec<f64>,
    /// `getColdCompositeCurve`'s loads, W.
    pub cold_curve_duty: Vec<f64>,
    /// `getColdCompositeCurve`'s temperatures, K.
    pub cold_curve_temperature: Vec<f64>,
    /// The stream rows.
    pub stream_results: Vec<LngStreamRow>,
    /// The zone rows.
    pub zones: Vec<LngZoneRow>,
    /// The cool-down rows.
    pub transient_points: Vec<LngTransientRow>,
    /// `CoreGeometry.getLength`, m.
    pub core_length: f64,
    /// `CoreGeometry.getWidth`, m.
    pub core_width: f64,
    /// `CoreGeometry.getHeight`, m.
    pub core_height: f64,
    /// `CoreGeometry.getNumberOfLayers`.
    pub core_layers: f64,
    /// `CoreGeometry.getWeight`, kg.
    pub core_weight: f64,
    /// `CoreGeometry.getVolume`, m3.
    pub core_volume: f64,
    /// `getCoreThermalMass`, J/K.
    pub core_thermal_mass: f64,
    /// The parent's `SolverStatus` name.
    pub solver_status: String,
    /// The parent's solver message.
    pub solver_message: String,
    /// `isMercuryRiskPresent`.
    pub mercury_risk_present: bool,
    /// `getMercuryRiskMessage`.
    pub mercury_risk_message: String,
    /// `getExchangerType`.
    pub exchanger_type: String,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

fn kelvin_temperature(name: &str, value: f64) -> Result<ThermodynamicTemperature> {
    if !(value.is_finite() && value > 0.0) {
        return Err(AzothError::invalid_input(
            name,
            format!("a temperature is positive and finite, and {value} is not"),
        ));
    }
    Ok(kelvins(value))
}

fn pascals_input(name: &str, value: f64) -> Result<Pressure> {
    if !(value.is_finite() && value > 0.0) {
        return Err(AzothError::invalid_input(
            name,
            format!("a pressure is positive and finite, and {value} is not"),
        ));
    }
    Ok(pascals(value))
}

fn whole(name: &str, value: f64) -> Result<usize> {
    if !(value.is_finite() && (value - value.round()).abs() <= 1.0e-9 && value >= 0.0) {
        return Err(AzothError::invalid_input(
            name,
            format!("a count is a non-negative whole number, and {value} is not"),
        ));
    }
    Ok(value.round() as usize)
}

fn fin_of(stream: &LngStream, index: usize) -> Result<Option<FinGeometry>> {
    if !stream.fin_enabled {
        let carries = stream.fin_height.is_some()
            || stream.fin_thickness.is_some()
            || stream.fin_pitch.is_some()
            || stream.strip_length.is_some()
            || stream.plate_thickness.is_some()
            || stream.fin_conductivity.is_some()
            || stream.fin_type.is_some();
        if carries {
            return Err(AzothError::invalid_input(
                "streams.fin_enabled",
                format!("stream {index} carries fin fields with fin_enabled false"),
            ));
        }
        return Ok(None);
    }
    let default = FinGeometry::default();
    let fin = FinGeometry {
        fin_height: stream.fin_height.unwrap_or(default.fin_height),
        fin_thickness: stream.fin_thickness.unwrap_or(default.fin_thickness),
        fin_pitch: stream.fin_pitch.unwrap_or(default.fin_pitch),
        strip_length: stream.strip_length.unwrap_or(default.strip_length),
        plate_thickness: stream.plate_thickness.unwrap_or(default.plate_thickness),
        fin_conductivity: stream.fin_conductivity.unwrap_or(default.fin_conductivity),
        fin_type: stream.fin_type.clone().unwrap_or(default.fin_type),
    };
    if fin.fin_height <= fin.fin_thickness || fin.fin_pitch <= fin.fin_thickness {
        return Err(AzothError::invalid_input(
            "streams.fin_height",
            format!("stream {index}'s fin height and pitch must exceed its thickness"),
        ));
    }
    Ok(Some(fin))
}

/// The LNG exchanger's run: its zone pass, sizing, cool-down and mercury screen.
///
/// # Errors
/// [`AzothError::InvalidInput`] for fewer than two streams, a composition that does not sum
/// to one, more than two unknown outlets, a zone count below one, a partial cool-down call,
/// a cool-down with no thermal mass or UA, or a fin row that contradicts itself; whatever
/// the databank or the flashes raise.
#[allow(clippy::too_many_arguments)] // one parameter per declared input
#[allow(clippy::option_if_let_else)] // the defaults read as a block
pub fn lng_heat_exchanger(
    components: &[String],
    eos: &str,
    stream_z: &[Vec<f64>],
    streams: &[LngStream],
    number_of_zones: Option<f64>,
    temperature_approach: Option<f64>,
    reference_temperature: Option<f64>,
    adaptive_refinement: Option<bool>,
    max_adaptive_zones: Option<f64>,
    adaptive_threshold_factor: Option<f64>,
    reuse_zone_flash_state: Option<bool>,
    flow_maldistribution_factor: Option<f64>,
    max_allowable_thermal_gradient: Option<f64>,
    core_length: Option<f64>,
    core_width: Option<f64>,
    core_height: Option<f64>,
    core_thermal_mass: Option<f64>,
    exchanger_type: Option<&str>,
    size_core: Option<bool>,
    cooldown_target_t: Option<f64>,
    cooldown_ambient_t: Option<f64>,
    cooldown_steps: Option<f64>,
    cooldown_hours: Option<f64>,
    mercury_ppb: Option<f64>,
) -> Result<LngHeatExchangerResult> {
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::LNG_HEAT_EXCHANGER_SPEC.input_checks(),
        |quantity| match quantity {
            "temperature_approach" => temperature_approach,
            _ => None,
        },
        &mut warnings,
    )?;
    let cubic = match eos {
        "srk" => Cubic::Srk,
        "pr" => Cubic::Pr,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("{other:?} is not a cubic this model has; use 'srk' or 'pr'"),
            ));
        }
    };
    let mut defaults = Settings {
        eos: cubic,
        ..Settings::default()
    };
    if let Some(value) = number_of_zones {
        let zones = whole("number_of_zones", value)?;
        if zones < 1 {
            return Err(AzothError::invalid_input(
                "number_of_zones",
                "the zone count is at least one",
            ));
        }
        defaults.number_of_zones = zones;
    }
    if let Some(value) = temperature_approach {
        defaults.temperature_approach = value;
    }
    if let Some(value) = reference_temperature {
        defaults.reference_temperature = value;
    }
    if let Some(value) = adaptive_refinement {
        defaults.adaptive_refinement = value;
    }
    if let Some(value) = max_adaptive_zones {
        defaults.max_adaptive_zones = whole("max_adaptive_zones", value)?;
    }
    if let Some(value) = adaptive_threshold_factor {
        defaults.adaptive_threshold_factor = value;
    }
    if let Some(value) = reuse_zone_flash_state {
        defaults.reuse_zone_flash_state = value;
    }
    if let Some(value) = flow_maldistribution_factor {
        if !(value.is_finite() && value > 0.0 && value <= 1.0) {
            return Err(AzothError::invalid_input(
                "flow_maldistribution_factor",
                "a maldistribution factor is in (0, 1]",
            ));
        }
        defaults.flow_maldistribution_factor = value;
    }
    if let Some(value) = max_allowable_thermal_gradient {
        defaults.max_allowable_thermal_gradient = value;
    }
    if let Some(value) = core_length {
        defaults.core.length = value;
    }
    if let Some(value) = core_width {
        defaults.core.width = value;
    }
    if let Some(value) = core_height {
        defaults.core.height = value;
    }
    if let Some(value) = core_thermal_mass {
        defaults.core_thermal_mass = value;
    }
    if let Some(value) = exchanger_type {
        defaults.exchanger_type = value.to_string();
    }
    if let Some(value) = size_core {
        defaults.size_core = value;
    }
    let cooldown_given = [
        cooldown_target_t.is_some(),
        cooldown_ambient_t.is_some(),
        cooldown_steps.is_some(),
        cooldown_hours.is_some(),
    ];
    if cooldown_given.iter().any(|given| *given) {
        if !cooldown_given.iter().all(|given| *given) {
            return Err(AzothError::invalid_input(
                "cooldown_target_t",
                "the cool-down needs its target, ambient, steps and hours together",
            ));
        }
        let steps = whole("cooldown_steps", cooldown_steps.unwrap_or(0.0))?;
        if steps < 1 {
            return Err(AzothError::invalid_input(
                "cooldown_steps",
                "the cool-down needs at least one step",
            ));
        }
        defaults.cooldown = Some(Cooldown {
            target_t: kelvin_temperature("cooldown_target_t", cooldown_target_t.unwrap_or(0.0))?,
            ambient_t: kelvin_temperature("cooldown_ambient_t", cooldown_ambient_t.unwrap_or(0.0))?,
            steps,
            // SI crosses in seconds; the class's argument is hours.
            total_hours: cooldown_hours.unwrap_or(0.0) / 3600.0,
        });
    }
    defaults.mercury_ppb = mercury_ppb;

    let mut kernel_streams = Vec::with_capacity(streams.len());
    for (index, stream) in streams.iter().enumerate() {
        kernel_streams.push(kernel::StreamInput {
            inlet_t: kelvin_temperature("streams.inlet_t", stream.inlet_t)?,
            inlet_p: pascals_input("streams.inlet_p", stream.inlet_p)?,
            mass_flow: stream.mass_flow,
            is_hot: stream.is_hot,
            pressure_drop: stream.pressure_drop.unwrap_or(0.0),
            outlet_t: stream
                .outlet_t
                .map(|value| kelvin_temperature("streams.outlet_t", value))
                .transpose()?,
            fin: fin_of(stream, index)?,
        });
    }
    if !(defaults.core.length.is_finite()
        && defaults.core.width.is_finite()
        && defaults.core.height.is_finite()
        && defaults.core_thermal_mass.is_finite())
    {
        return Err(AzothError::invalid_input(
            "core_length",
            "the core geometry and thermal mass are finite",
        ));
    }
    if !(defaults.core.length >= 0.0
        && defaults.core.width >= 0.0
        && defaults.core.height >= 0.0
        && defaults.core_thermal_mass >= 0.0)
    {
        return Err(AzothError::invalid_input(
            "core_thermal_mass",
            "the core geometry and thermal mass are non-negative",
        ));
    }
    let settings = Settings {
        eos: cubic,
        ..defaults
    };

    let request = kernel::Request {
        components,
        stream_z,
        streams: &kernel_streams,
        settings: &settings,
    };
    let outcome = kernel::run(&request)?;
    warnings.extend(outcome.warnings);

    Ok(LngHeatExchangerResult {
        duty: outcome.duty_w,
        energy_residual: outcome.energy_residual_kw * 1000.0,
        pinch: outcome.pinch_c,
        specified_approach: settings.temperature_approach,
        maximum_feasible_approach: outcome.maximum_feasible_approach_c,
        ua: outcome.ua_w_per_k,
        outlet_temperatures: outcome
            .outlet_t_c
            .iter()
            .map(|value| value + 273.15)
            .collect(),
        mita: outcome.mita_c,
        mita_zone_index: outcome.mita_zone_index as f64,
        number_of_effective_zones: outcome.ua_per_zone.len() as f64,
        ua_per_zone: outcome.ua_per_zone.clone(),
        mita_per_zone: outcome.mita_per_zone.clone(),
        exergy_destruction_per_zone: outcome
            .exergy_per_zone
            .iter()
            .map(|value| value * 1000.0)
            .collect(),
        total_exergy_destruction: outcome.total_exergy_kw * 1000.0,
        second_law_efficiency: outcome.second_law_efficiency,
        has_freeze_out_risk: outcome.freeze_risk.iter().any(|risk| *risk),
        thermal_stress_warning: outcome.stress_warning,
        thermal_gradient_per_zone: outcome.gradient_per_zone.clone(),
        zone_temperature_hot: outcome
            .zone_hot_c
            .iter()
            .map(|value| value + 273.15)
            .collect(),
        zone_temperature_cold: outcome
            .zone_cold_c
            .iter()
            .map(|value| value + 273.15)
            .collect(),
        hot_curve_duty: outcome
            .hot_curve
            .iter()
            .map(|(load, _)| load * 1000.0)
            .collect(),
        hot_curve_temperature: outcome
            .hot_curve
            .iter()
            .map(|(_, temperature)| temperature + 273.15)
            .collect(),
        cold_curve_duty: outcome
            .cold_curve
            .iter()
            .map(|(load, _)| load * 1000.0)
            .collect(),
        cold_curve_temperature: outcome
            .cold_curve
            .iter()
            .map(|(_, temperature)| temperature + 273.15)
            .collect(),
        stream_results: outcome
            .streams
            .iter()
            .enumerate()
            .map(|(index, row)| LngStreamRow {
                index: index as f64,
                is_hot: row.is_hot,
                inlet_t: row.inlet_t_c + 273.15,
                outlet_t: row.outlet_t_c + 273.15,
                inlet_p: row.inlet_p_bara * 1.0e5,
                duty: row.load_kw * 1000.0,
                computed_dp: row.computed_dp_bar * 1.0e5,
                j_factor: row.j_factor,
                f_factor: row.f_factor,
                fin_hydraulic_diameter: row.fin.map(|fin| fin.0),
                fin_sigma: row.fin.map(|fin| fin.1),
                fin_beta: row.fin.map(|fin| fin.2),
            })
            .collect(),
        zones: outcome
            .ua_per_zone
            .iter()
            .enumerate()
            .map(|(index, ua)| LngZoneRow {
                index: index as f64,
                ua: *ua,
                mita: outcome.mita_per_zone[index],
                exergy_destruction: outcome.exergy_per_zone[index] * 1000.0,
                thermal_gradient: outcome.gradient_per_zone[index],
                freeze_out_risk: outcome.freeze_risk[index],
            })
            .collect(),
        transient_points: outcome
            .transient
            .iter()
            .map(|point| LngTransientRow {
                // The row's unit is hours; the result crosses SI.
                time: point.time_hours * 3600.0,
                metal_temperature: point.metal_temperature_c + 273.15,
                fluid_outlet_temperature: point.fluid_outlet_temperature_c + 273.15,
                duty: point.duty_kw * 1000.0,
            })
            .collect(),
        core_length: outcome.core.length,
        core_width: outcome.core.width,
        core_height: outcome.core.height,
        core_layers: f64::from(outcome.core.number_of_layers),
        core_weight: outcome.core.weight,
        core_volume: outcome.core.volume(),
        core_thermal_mass: outcome.core_thermal_mass,
        solver_status: outcome.solver_status,
        solver_message: outcome.solver_message,
        mercury_risk_present: outcome.mercury_risk_present,
        mercury_risk_message: outcome.mercury_risk_message,
        exchanger_type: outcome.exchanger_type,
        warnings,
    })
}
