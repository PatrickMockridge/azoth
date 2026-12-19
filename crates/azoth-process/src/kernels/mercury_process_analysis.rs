//! `process.mercury_process_analysis` - mercury through a recorded process.
//!
//! `MercuryProcessAnalyzer` walks a live `ProcessSystem`. This port takes the same
//! information as recorded rows: the streams' states, the units and the unit graph.
//! The discovery, the labels and the feed/product rule follow `analyzeUnits`; the
//! per-stream distribution is `eos.mercury_phase_equilibrium` on the stream's state;
//! and a separator's free-mercury accumulator is the caller's recorded value, not a
//! separator the port runs.

use std::collections::{HashMap, HashSet};

use azoth_core::units::{kelvins, pascals};
use azoth_core::{AzothError, Result};
use azoth_eos::{Cubic, databank, mercury_phase_equilibrium};

/// `MercuryStreamResult.MINIMUM_MASS_FLOW`, kg/s.
const MINIMUM_MASS_FLOW: f64 = 1.0e-12;
/// `MercuryStreamResult.FREE_MERCURY_TOLERANCE`.
const FREE_MERCURY_TOLERANCE: f64 = 1.0e-3;
/// `MercuryProcessAnalyzer.DEFAULT_MOLAR_MASS`, kg/mol.
const DEFAULT_MOLAR_MASS: f64 = 0.20059;
/// How far a stream composition may sit from one.
const COMPOSITION_TOLERANCE: f64 = 1.0e-9;

/// Which side of a unit an edge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// An inlet stream.
    Inlet,
    /// An outlet stream.
    Outlet,
}

impl Side {
    /// Parse the model's spelling.
    ///
    /// # Errors
    /// [`AzothError::InvalidInput`] for anything but `inlet` or `outlet`.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "inlet" => Ok(Self::Inlet),
            "outlet" => Ok(Self::Outlet),
            other => Err(AzothError::invalid_input(
                "edges.side",
                format!("{other:?} is not `inlet` or `outlet`"),
            )),
        }
    }
}

/// One stream's recorded state.
pub struct StreamInput<'a> {
    /// The stream's NeqSim name.
    pub label: &'a str,
    /// The fluid's total molar flow, mol/s.
    pub n: f64,
    /// The overall composition on the union slate.
    pub z: &'a [f64],
    /// The absolute pressure, Pa.
    pub p: f64,
    /// The absolute temperature, K.
    pub t: f64,
    /// The mass flow, kg/s.
    pub mass_flow: f64,
}

/// One unit operation's recorded row.
pub struct UnitInput<'a> {
    /// The unit's name.
    pub name: &'a str,
    /// The NeqSim class's simple name.
    pub unit_class: &'a str,
    /// Whether the unit is itself a stream.
    pub is_stream: bool,
    /// For a stream unit, the index of its own stream.
    pub stream_index: Option<usize>,
    /// Whether the unit is a separator.
    pub is_separator: bool,
    /// The recorded free-mercury state.
    pub free_mercury_state: &'a str,
    /// The recorded free-mercury accumulation, mol/s.
    pub free_mercury_accumulation: f64,
}

/// One graph edge: a stream on one side of a unit.
pub struct EdgeInput {
    /// The unit's index in the unit list.
    pub unit_index: usize,
    /// The stream's index in the stream list.
    pub stream_index: usize,
    /// The side.
    pub side: Side,
    /// The stream's position in the unit's list on that side.
    pub stream_order: usize,
}

/// The analyzer's recorded request.
pub struct AnalysisRequest<'a> {
    /// The union component slate.
    pub components: &'a [String],
    /// The fluid model.
    pub eos: &'a str,
    /// The streams.
    pub streams: &'a [StreamInput<'a>],
    /// The units.
    pub units: &'a [UnitInput<'a>],
    /// The edges.
    pub edges: &'a [EdgeInput],
}

/// One phase of one stream.
#[derive(Debug, Clone)]
pub struct PhaseOutcome {
    /// `gas`, `oil`, `aqueous` or `liquid`.
    pub phase_type: String,
    /// The phase's mercury mole fraction.
    pub mercury_mole_fraction: f64,
    /// The dissolved mercury in the phase, mol/s.
    pub mercury_flow: f64,
    /// The phase's molar mass, kg/mol.
    pub molar_mass: f64,
    /// The concentration, ug/Sm3.
    pub ug_sm3: f64,
    /// The concentration, ug/Nm3.
    pub ug_nm3: f64,
    /// The concentration, ug/kg.
    pub ug_per_kg: f64,
    /// The concentration, ppb.
    pub ppb: f64,
}

/// One stream's answer.
#[derive(Debug, Clone)]
pub struct StreamOutcome {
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
    /// The temperature, K.
    pub temperature: f64,
    /// The absolute pressure, Pa.
    pub pressure: f64,
    /// The mass flow, kg/s.
    pub mass_flow: f64,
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
    /// The fluid phases.
    pub phases: Vec<PhaseOutcome>,
}

/// One unit's balance.
#[derive(Debug, Clone)]
pub struct UnitOutcome {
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

/// The process's answer.
#[derive(Debug, Clone)]
pub struct AnalysisOutcome {
    /// The streams in discovery order.
    pub streams: Vec<StreamOutcome>,
    /// The non-stream units with a connection.
    pub units: Vec<UnitOutcome>,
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
    /// The mercury molar mass, kg/mol.
    pub mercury_molar_mass: f64,
}

fn register(index: usize, seen: &mut [bool], order: &mut Vec<usize>) {
    if !seen[index] {
        seen[index] = true;
        order.push(index);
    }
}

/// One recorded process analysis.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a composition that does not sum to one, a
/// stream or unit index out of range, a stream unit without its own index, a
/// non-separator carrying an accumulation, a side that is not inlet or outlet, or
/// a unit's stream order that is not a permutation of its list.
/// [`AzothError::PropertyUnavailable`] when the databank cannot give the mercury
/// molar mass. Whatever the per-stream equilibrium raises is a stream status, not
/// an error.
pub fn analyze(request: &AnalysisRequest<'_>) -> Result<AnalysisOutcome> {
    let names: Vec<&str> = request.components.iter().map(String::as_str).collect();
    if names.is_empty() {
        return Err(AzothError::invalid_input(
            "components",
            "a process analysis needs at least one component",
        ));
    }
    for (index, stream) in request.streams.iter().enumerate() {
        if stream.z.len() != names.len() {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!(
                    "stream {index} has {} entries for {} components",
                    stream.z.len(),
                    names.len()
                ),
            ));
        }
        if stream
            .z
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!("stream {index} carries a negative or non-finite mole fraction"),
            ));
        }
        let sum: f64 = stream.z.iter().sum();
        if (sum - 1.0).abs() > COMPOSITION_TOLERANCE {
            return Err(AzothError::invalid_input(
                "stream_z",
                format!("stream {index} sums to {sum} rather than one"),
            ));
        }
        if !(stream.p.is_finite() && stream.p > 0.0) {
            return Err(AzothError::invalid_input(
                "stream_p",
                format!(
                    "stream {index}'s pressure is positive, and {} is not",
                    stream.p
                ),
            ));
        }
        if !(stream.t.is_finite() && stream.t > 0.0) {
            return Err(AzothError::invalid_input(
                "stream_t",
                format!(
                    "stream {index}'s temperature is positive, and {} is not",
                    stream.t
                ),
            ));
        }
        if !(stream.n.is_finite() && stream.n >= 0.0) {
            return Err(AzothError::invalid_input(
                "stream_n",
                format!("stream {index}'s molar flow is non-negative"),
            ));
        }
        if !(stream.mass_flow.is_finite() && stream.mass_flow >= 0.0) {
            return Err(AzothError::invalid_input(
                "stream_mass_flow",
                format!("stream {index}'s mass flow is non-negative"),
            ));
        }
    }
    for (index, unit) in request.units.iter().enumerate() {
        if unit.is_stream && unit.stream_index.is_none() {
            return Err(AzothError::invalid_input(
                "units.stream_index",
                format!("stream unit {index} needs its own stream index"),
            ));
        }
        if !unit.is_stream && unit.stream_index.is_some() {
            return Err(AzothError::invalid_input(
                "units.stream_index",
                format!("unit {index} is not a stream and carries a stream index"),
            ));
        }
        if let Some(stream) = unit.stream_index {
            if stream >= request.streams.len() {
                return Err(AzothError::invalid_input(
                    "units.stream_index",
                    format!(
                        "unit {index} names stream {stream} of {}",
                        request.streams.len()
                    ),
                ));
            }
        }
        if !matches!(unit.free_mercury_state, "none" | "liquid" | "solid") {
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
    }
    let mut inlets: Vec<Vec<usize>> = vec![Vec::new(); request.units.len()];
    let mut outlets: Vec<Vec<usize>> = vec![Vec::new(); request.units.len()];
    for (edge_index, edge) in request.edges.iter().enumerate() {
        if edge.unit_index >= request.units.len() {
            return Err(AzothError::invalid_input(
                "edges.unit_order",
                format!(
                    "edge {edge_index} names unit {} of {}",
                    edge.unit_index,
                    request.units.len()
                ),
            ));
        }
        if edge.stream_index >= request.streams.len() {
            return Err(AzothError::invalid_input(
                "edges.stream_index",
                format!(
                    "edge {edge_index} names stream {} of {}",
                    edge.stream_index,
                    request.streams.len()
                ),
            ));
        }
        match edge.side {
            Side::Inlet => inlets[edge.unit_index].push(edge_index),
            Side::Outlet => outlets[edge.unit_index].push(edge_index),
        }
    }
    for list in inlets.iter_mut().chain(outlets.iter_mut()) {
        list.sort_by_key(|&edge| request.edges[edge].stream_order);
        for (position, &edge) in list.iter().enumerate() {
            if request.edges[edge].stream_order != position {
                return Err(AzothError::invalid_input(
                    "edges.stream_order",
                    "a unit's stream orders are a permutation of 0..n",
                ));
            }
        }
    }

    let stream_count = request.streams.len();
    let mut source: Vec<Option<String>> = vec![None; stream_count];
    let mut used = vec![false; stream_count];
    let mut seen = vec![false; stream_count];
    let mut order: Vec<usize> = Vec::with_capacity(stream_count);
    for (unit_index, unit) in request.units.iter().enumerate() {
        let incoming = &inlets[unit_index];
        let outgoing = &outlets[unit_index];
        if unit.is_stream {
            let Some(own) = unit.stream_index else {
                continue;
            };
            register(own, &mut seen, &mut order);
            for &edge in incoming {
                let inlet = request.edges[edge].stream_index;
                if inlet == own {
                    continue;
                }
                register(inlet, &mut seen, &mut order);
                used[inlet] = true;
                if source[own].is_none() {
                    source[own] = Some(request.streams[inlet].label.to_string());
                }
            }
        } else {
            for &edge in incoming {
                let inlet = request.edges[edge].stream_index;
                register(inlet, &mut seen, &mut order);
                used[inlet] = true;
            }
            for &edge in outgoing {
                let outlet = request.edges[edge].stream_index;
                register(outlet, &mut seen, &mut order);
                if source[outlet].is_none() {
                    source[outlet] = Some(unit.name.to_string());
                }
            }
        }
    }
    if let Some(unreferenced) = (0..stream_count).find(|&index| !seen[index]) {
        return Err(AzothError::invalid_input(
            "units",
            format!(
                "stream {unreferenced} ({}) is named by no unit",
                request.streams[unreferenced].label
            ),
        ));
    }

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &index in &order {
        *counts.entry(request.streams[index].label).or_insert(0) += 1;
    }
    let mut taken: HashSet<String> = HashSet::new();
    let mut labels: Vec<Option<String>> = vec![None; stream_count];
    for &index in &order {
        let name = request.streams[index].label;
        let base = if counts[name] > 1 && source[index].is_some() {
            format!("{}.{}", source[index].as_deref().unwrap_or(""), name)
        } else {
            name.to_string()
        };
        let mut label = base.clone();
        let mut number = 2;
        while !taken.insert(label.clone()) {
            label = format!("{base} ({number})");
            number += 1;
        }
        labels[index] = Some(label);
    }

    let mercury = names
        .iter()
        .position(|name| name.eq_ignore_ascii_case("mercury"));
    let mut by_index: Vec<Option<StreamOutcome>> = Vec::with_capacity(stream_count);
    for index in 0..stream_count {
        let label = labels[index]
            .clone()
            .expect("every stream is registered, so every stream has a label");
        let outcome = stream_outcome(
            &request.streams[index],
            label,
            source[index].clone().unwrap_or_default(),
            source[index].is_none(),
            !used[index],
            mercury,
            &names,
            request.eos,
        );
        by_index.push(Some(outcome));
    }

    let mut unit_outcomes: Vec<UnitOutcome> = Vec::with_capacity(request.units.len());
    for (unit_index, unit) in request.units.iter().enumerate() {
        if unit.is_stream {
            continue;
        }
        let incoming = &inlets[unit_index];
        let outgoing = &outlets[unit_index];
        if incoming.is_empty() && outgoing.is_empty() {
            continue;
        }
        let mercury_in: f64 = incoming
            .iter()
            .map(|&edge| {
                by_index[request.edges[edge].stream_index]
                    .as_ref()
                    .map_or(0.0, |stream| stream.mercury_flow)
            })
            .sum();
        let mercury_out: f64 = outgoing
            .iter()
            .map(|&edge| {
                by_index[request.edges[edge].stream_index]
                    .as_ref()
                    .map_or(0.0, |stream| stream.mercury_flow)
            })
            .sum();
        let (free, state) = if unit.is_separator {
            (
                unit.free_mercury_accumulation,
                unit.free_mercury_state.to_string(),
            )
        } else {
            (0.0, "none".to_string())
        };
        unit_outcomes.push(UnitOutcome {
            name: unit.name.to_string(),
            unit_class: unit.unit_class.to_string(),
            mercury_in,
            mercury_out,
            mercury_retained: mercury_in - mercury_out,
            free_mercury_accumulation: free,
            free_mercury_state: state,
        });
    }

    let mut feed_mercury_flow = 0.0;
    let mut product_mercury_flow = 0.0;
    let mut maximum_saturation_ratio: f64 = 0.0;
    for &index in &order {
        if let Some(stream) = by_index[index].as_ref() {
            if source[index].is_none() {
                feed_mercury_flow += stream.mercury_flow;
            }
            if !used[index] {
                product_mercury_flow += stream.mercury_flow;
            }
            maximum_saturation_ratio = maximum_saturation_ratio.max(stream.saturation_ratio);
        }
    }
    let retained_mercury_flow: f64 = unit_outcomes.iter().map(|unit| unit.mercury_retained).sum();
    let free_mercury_accumulation: f64 = unit_outcomes
        .iter()
        .map(|unit| unit.free_mercury_accumulation)
        .sum();
    let balance_error = feed_mercury_flow - product_mercury_flow - retained_mercury_flow;
    let has_free_mercury = by_index
        .iter()
        .flatten()
        .any(|stream| stream.free_mercury_flow > 0.0)
        || unit_outcomes
            .iter()
            .any(|unit| unit.free_mercury_accumulation > 0.0);

    let mercury_molar_mass = match mercury {
        Some(index) => {
            let (mixture, _ideal_gas) = databank::mixture_of(&names, Cubic::Srk, None)?;
            mixture
                .components()
                .get(index)
                .and_then(|component| component.molar_mass)
                .ok_or_else(|| {
                    AzothError::property_unavailable(
                        "mercury",
                        "molar_mass",
                        "the databank entry carries none",
                    )
                })?
        }
        None => DEFAULT_MOLAR_MASS,
    };

    let mut streams: Vec<StreamOutcome> = Vec::with_capacity(order.len());
    for &index in &order {
        streams.push(
            by_index[index]
                .take()
                .expect("every ordered stream was computed"),
        );
    }

    Ok(AnalysisOutcome {
        streams,
        units: unit_outcomes,
        feed_mercury_flow,
        product_mercury_flow,
        retained_mercury_flow,
        free_mercury_accumulation,
        balance_error,
        maximum_saturation_ratio,
        has_free_mercury,
        mercury_molar_mass,
    })
}

#[allow(clippy::too_many_arguments)] // one per recorded state
fn stream_outcome(
    stream: &StreamInput<'_>,
    label: String,
    source_unit: String,
    feed: bool,
    product: bool,
    mercury: Option<usize>,
    names: &[&str],
    eos: &str,
) -> StreamOutcome {
    let mut outcome = StreamOutcome {
        label,
        stream_name: stream.label.to_string(),
        source_unit,
        feed,
        product,
        status: "ok".to_string(),
        temperature: stream.t,
        pressure: stream.p,
        mass_flow: stream.mass_flow,
        mercury_flow: 0.0,
        free_mercury_flow: 0.0,
        dissolved_mercury_flow: 0.0,
        saturation_ratio: 0.0,
        free_mercury_state: "none".to_string(),
        phases: Vec::new(),
    };
    if stream.mass_flow.is_nan() || stream.mass_flow <= MINIMUM_MASS_FLOW {
        outcome.mass_flow = 0.0;
        outcome.status = "no flow".to_string();
        return outcome;
    }
    let Some(mercury) = mercury else {
        outcome.status = "no mercury".to_string();
        return outcome;
    };
    let total = stream.n * stream.z[mercury];
    if total.is_nan() || total <= 0.0 {
        outcome.status = "no mercury".to_string();
        return outcome;
    }
    outcome.mercury_flow = total;
    match mercury_phase_equilibrium(
        names,
        eos,
        kelvins(stream.t),
        pascals(stream.p),
        stream.z,
        Some(stream.n),
    ) {
        Ok(equilibrium) => {
            outcome.saturation_ratio = equilibrium.saturation_ratio;
            let free = equilibrium.free_mercury_moles;
            if free > FREE_MERCURY_TOLERANCE * total {
                outcome.free_mercury_flow = free;
                outcome.free_mercury_state = equilibrium.free_mercury_state.clone();
            }
            outcome.dissolved_mercury_flow = total - outcome.free_mercury_flow;
            for phase in 0..equilibrium.phase_kinds.len() {
                outcome.phases.push(PhaseOutcome {
                    phase_type: equilibrium.phase_kinds[phase].clone(),
                    mercury_mole_fraction: equilibrium.phase_mercury_mole_fractions[phase],
                    mercury_flow: equilibrium.phase_mercury_moles[phase],
                    molar_mass: equilibrium.phase_molar_masses[phase].value,
                    ug_sm3: equilibrium.phase_mercury_ug_sm3[phase],
                    ug_nm3: equilibrium.phase_mercury_ug_nm3[phase],
                    ug_per_kg: equilibrium.phase_mercury_ug_per_kg[phase],
                    ppb: equilibrium.phase_mercury_ppb[phase],
                });
            }
        }
        Err(error) => {
            outcome.status = format!("failed: {error}");
            outcome.dissolved_mercury_flow = total;
        }
    }
    outcome
}
