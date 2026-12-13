//! `process.mercury_process_analysis` - mercury through a recorded process.
//!
//! Spec: `specs/models/process/mercury_process_analysis.toml`. The arithmetic is
//! [`crate::kernels::mercury_process_analysis`]; the per-stream distribution is the
//! registered `eos.mercury_phase_equilibrium`.

use azoth_core::units::{
    MassRate, MolarMass, Pressure, ThermodynamicTemperature, kelvins, kilograms_per_mole,
    kilograms_per_second, pascals,
};
use azoth_core::{AzothError, Result, Warning};
use serde::Serialize;

use crate::executor::json::{scalar, warnings as wire_warnings};
use crate::kernels::mercury_process_analysis::{
    self as kernel, AnalysisRequest, EdgeInput, Side, StreamInput, UnitInput,
};

/// One unit operation, as the caller records it.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryProcessUnit {
    /// The unit's name.
    pub name: String,
    /// The NeqSim class's simple name.
    pub unit_class: String,
    /// Whether the unit is itself a stream.
    pub is_stream: bool,
    /// For a stream unit, the index of its own stream.
    pub stream_index: Option<f64>,
    /// Whether the unit is a separator.
    pub is_separator: bool,
    /// `none`, `liquid` or `solid`.
    pub free_mercury_state: String,
    /// The recorded free-mercury accumulation, mol/s.
    pub free_mercury_accumulation: f64,
}

/// One stream on one side of a unit.
#[derive(Debug, Clone, PartialEq)]
pub struct MercuryProcessEdge {
    /// The unit's name.
    pub unit_name: String,
    /// The unit's position in the unit list.
    pub unit_order: f64,
    /// The stream's index.
    pub stream_index: f64,
    /// `inlet` or `outlet`.
    pub side: String,
    /// The stream's position in the unit's list on that side.
    pub stream_order: f64,
}

/// One stream row of the report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryProcessStreamRow {
    /// The report's unique label.
    pub label: String,
    /// The stream's own name.
    pub stream_name: String,
    /// The producing unit; empty for a feed.
    pub source_unit: String,
    /// Whether no unit produces the stream.
    pub feed: bool,
    /// Whether no unit consumes the stream.
    pub product: bool,
    /// `ok`, `no flow`, `no mercury` or `failed: <message>`.
    pub status: String,
    /// The temperature.
    #[serde(serialize_with = "scalar")]
    pub temperature: ThermodynamicTemperature,
    /// The absolute pressure.
    #[serde(serialize_with = "scalar")]
    pub pressure: Pressure,
    /// The mass flow.
    #[serde(serialize_with = "scalar")]
    pub mass_flow: MassRate,
    /// The total mercury, mol/s.
    pub mercury_flow: f64,
    /// The free mercury, mol/s.
    pub free_mercury_flow: f64,
    /// The total less the free, mol/s.
    pub dissolved_mercury_flow: f64,
    /// The saturation ratio.
    pub saturation_ratio: f64,
    /// `none`, `liquid` or `solid`.
    pub free_mercury_state: String,
    /// The number of fluid phases.
    pub phase_count: u32,
}

/// One phase row of the report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryProcessPhaseRow {
    /// The stream's label.
    pub stream_label: String,
    /// The phase's position in the stream's list.
    pub phase_index: u32,
    /// `gas`, `oil`, `aqueous` or `liquid`.
    pub phase_type: String,
    /// The phase's mercury mole fraction.
    pub mercury_mole_fraction: f64,
    /// The dissolved mercury in the phase, mol/s.
    pub mercury_flow: f64,
    /// The phase's molar mass.
    #[serde(serialize_with = "scalar")]
    pub phase_molar_mass: MolarMass,
    /// The concentration, ug/Sm3.
    pub mercury_ug_sm3: f64,
    /// The concentration, ug/Nm3.
    pub mercury_ug_nm3: f64,
    /// The concentration, ug/kg.
    pub mercury_ug_per_kg: f64,
    /// The concentration, ppb.
    pub mercury_ppb: f64,
}

/// One unit row of the report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryProcessUnitRow {
    /// The unit's name.
    pub name: String,
    /// The unit's class simple name.
    pub unit_class: String,
    /// The inlets' total mercury, mol/s.
    pub mercury_in: f64,
    /// The outlets' total mercury, mol/s.
    pub mercury_out: f64,
    /// The inlet less the outlet, mol/s.
    pub mercury_retained: f64,
    /// A separator's recorded accumulation, mol/s.
    pub free_mercury_accumulation: f64,
    /// A separator's recorded state.
    pub free_mercury_state: String,
}

/// Result of `process.mercury_process_analysis`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MercuryProcessAnalysisResult {
    /// The streams in discovery order.
    pub streams: Vec<MercuryProcessStreamRow>,
    /// The fluid phases of every stream with a distribution.
    pub phases: Vec<MercuryProcessPhaseRow>,
    /// The non-stream units with a connection.
    pub units: Vec<MercuryProcessUnitRow>,
    /// The feed streams' total mercury, mol/s.
    pub feed_mercury_flow: f64,
    /// The product streams' total mercury, mol/s.
    pub product_mercury_flow: f64,
    /// The units' retained mercury, mol/s.
    pub retained_mercury_flow: f64,
    /// The units' free-mercury accumulation, mol/s.
    pub free_mercury_accumulation: f64,
    /// `feed - product - retained`, mol/s.
    pub balance_error: f64,
    /// The largest stream saturation ratio.
    pub maximum_saturation_ratio: f64,
    /// Whether any stream carries free mercury or any unit accumulates it.
    pub has_free_mercury: bool,
    /// The mercury molar mass.
    #[serde(serialize_with = "scalar")]
    pub mercury_molar_mass: MolarMass,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

fn whole(name: &str, value: f64) -> Result<usize> {
    if !(value.is_finite() && (value - value.round()).abs() <= 1.0e-9 && value >= 0.0) {
        return Err(AzothError::invalid_input(
            name,
            format!("a row index is a non-negative whole number, and {value} is not"),
        ));
    }
    Ok(value.round() as usize)
}

/// The mercury through one recorded process.
///
/// # Errors
/// [`AzothError::InvalidInput`] for mismatched array lengths, a composition that does
/// not sum to one, a malformed unit or edge row, an unknown EOS, or an index out of
/// range; whatever the databank or the per-stream equilibrium raises at the process
/// level (a per-stream equilibrium failure is a stream status instead).
#[allow(clippy::too_many_arguments)] // one parameter per declared input
pub fn mercury_process_analysis(
    components: &[String],
    eos: &str,
    stream_labels: &[String],
    stream_n: &[f64],
    stream_z: &[Vec<f64>],
    stream_p: &[Pressure],
    stream_t: &[ThermodynamicTemperature],
    stream_mass_flow: &[MassRate],
    units: &[MercuryProcessUnit],
    edges: &[MercuryProcessEdge],
) -> Result<MercuryProcessAnalysisResult> {
    if !matches!(eos, "umr_pru_mc" | "srk" | "pr" | "srk_twucoon_statoil") {
        return Err(AzothError::invalid_input(
            "eos",
            format!("{eos:?} is not a fluid model this analysis has"),
        ));
    }
    let count = stream_labels.len();
    for (name, length) in [
        ("stream_n", stream_n.len()),
        ("stream_z", stream_z.len()),
        ("stream_p", stream_p.len()),
        ("stream_t", stream_t.len()),
        ("stream_mass_flow", stream_mass_flow.len()),
    ] {
        if length != count {
            return Err(AzothError::invalid_input(
                name,
                format!("{length} entries against {count} stream labels"),
            ));
        }
    }

    let mut kernel_streams: Vec<StreamInput<'_>> = Vec::with_capacity(count);
    for index in 0..count {
        kernel_streams.push(StreamInput {
            label: &stream_labels[index],
            n: stream_n[index],
            z: &stream_z[index],
            p: stream_p[index].value,
            t: stream_t[index].value,
            mass_flow: stream_mass_flow[index].value,
        });
    }

    let mut kernel_units: Vec<UnitInput<'_>> = Vec::with_capacity(units.len());
    for (index, unit) in units.iter().enumerate() {
        let stream_index = unit
            .stream_index
            .map(|value| whole(&format!("units[{index}].stream_index"), value))
            .transpose()?;
        if unit.is_stream && stream_index.is_none() {
            return Err(AzothError::invalid_input(
                "units.stream_index",
                format!("stream unit {index} needs its own stream index"),
            ));
        }
        if !unit.is_stream && stream_index.is_some() {
            return Err(AzothError::invalid_input(
                "units.stream_index",
                format!("unit {index} is not a stream and carries a stream index"),
            ));
        }
        if !matches!(
            unit.free_mercury_state.as_str(),
            "none" | "liquid" | "solid"
        ) {
            return Err(AzothError::invalid_input(
                "units.free_mercury_state",
                format!(
                    "unit {index}'s state {:?} is not none, liquid or solid",
                    unit.free_mercury_state
                ),
            ));
        }
        if !unit.is_separator
            && (unit.free_mercury_accumulation != 0.0 || unit.free_mercury_state != "none")
        {
            return Err(AzothError::invalid_input(
                "units.free_mercury_accumulation",
                format!("unit {index} is not a separator and carries free mercury"),
            ));
        }
        kernel_units.push(UnitInput {
            name: &unit.name,
            unit_class: &unit.unit_class,
            is_stream: unit.is_stream,
            stream_index,
            is_separator: unit.is_separator,
            free_mercury_state: &unit.free_mercury_state,
            free_mercury_accumulation: unit.free_mercury_accumulation,
        });
    }

    let mut kernel_edges: Vec<EdgeInput> = Vec::with_capacity(edges.len());
    for (index, edge) in edges.iter().enumerate() {
        let unit_index = whole(&format!("edges[{index}].unit_order"), edge.unit_order)?;
        let stream_index = whole(&format!("edges[{index}].stream_index"), edge.stream_index)?;
        let stream_order = whole(&format!("edges[{index}].stream_order"), edge.stream_order)?;
        let Some(unit) = units.get(unit_index) else {
            return Err(AzothError::invalid_input(
                "edges.unit_order",
                format!("edge {index} names unit {unit_index} of {}", units.len()),
            ));
        };
        if unit.name != edge.unit_name {
            return Err(AzothError::invalid_input(
                "edges.unit_name",
                format!(
                    "edge {index} names {:?} at unit {unit_index}, which is {:?}",
                    edge.unit_name, unit.name
                ),
            ));
        }
        if stream_index >= count {
            return Err(AzothError::invalid_input(
                "edges.stream_index",
                format!("edge {index} names stream {stream_index} of {count}"),
            ));
        }
        kernel_edges.push(EdgeInput {
            unit_index,
            stream_index,
            side: Side::parse(&edge.side)?,
            stream_order,
        });
    }

    let outcome = kernel::analyze(&AnalysisRequest {
        components,
        eos,
        streams: &kernel_streams,
        units: &kernel_units,
        edges: &kernel_edges,
    })?;

    let mut streams = Vec::with_capacity(outcome.streams.len());
    let mut phases = Vec::new();
    for stream in &outcome.streams {
        streams.push(MercuryProcessStreamRow {
            label: stream.label.clone(),
            stream_name: stream.stream_name.clone(),
            source_unit: stream.source_unit.clone(),
            feed: stream.feed,
            product: stream.product,
            status: stream.status.clone(),
            temperature: kelvins(stream.temperature),
            pressure: pascals(stream.pressure),
            mass_flow: kilograms_per_second(stream.mass_flow),
            mercury_flow: stream.mercury_flow,
            free_mercury_flow: stream.free_mercury_flow,
            dissolved_mercury_flow: stream.dissolved_mercury_flow,
            saturation_ratio: stream.saturation_ratio,
            free_mercury_state: stream.free_mercury_state.clone(),
            phase_count: u32::try_from(stream.phases.len()).unwrap_or(u32::MAX),
        });
        for (index, phase) in stream.phases.iter().enumerate() {
            phases.push(MercuryProcessPhaseRow {
                stream_label: stream.label.clone(),
                phase_index: u32::try_from(index).unwrap_or(u32::MAX),
                phase_type: phase.phase_type.clone(),
                mercury_mole_fraction: phase.mercury_mole_fraction,
                mercury_flow: phase.mercury_flow,
                phase_molar_mass: kilograms_per_mole(phase.molar_mass),
                mercury_ug_sm3: phase.ug_sm3,
                mercury_ug_nm3: phase.ug_nm3,
                mercury_ug_per_kg: phase.ug_per_kg,
                mercury_ppb: phase.ppb,
            });
        }
    }
    let units = outcome
        .units
        .iter()
        .map(|unit| MercuryProcessUnitRow {
            name: unit.name.clone(),
            unit_class: unit.unit_class.clone(),
            mercury_in: unit.mercury_in,
            mercury_out: unit.mercury_out,
            mercury_retained: unit.mercury_retained,
            free_mercury_accumulation: unit.free_mercury_accumulation,
            free_mercury_state: unit.free_mercury_state.clone(),
        })
        .collect();

    Ok(MercuryProcessAnalysisResult {
        streams,
        phases,
        units,
        feed_mercury_flow: outcome.feed_mercury_flow,
        product_mercury_flow: outcome.product_mercury_flow,
        retained_mercury_flow: outcome.retained_mercury_flow,
        free_mercury_accumulation: outcome.free_mercury_accumulation,
        balance_error: outcome.balance_error,
        maximum_saturation_ratio: outcome.maximum_saturation_ratio,
        has_free_mercury: outcome.has_free_mercury,
        mercury_molar_mass: kilograms_per_mole(outcome.mercury_molar_mass),
        warnings: Vec::new(),
    })
}
