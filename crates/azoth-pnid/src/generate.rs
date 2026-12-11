//! A first-cut P&ID from a flowsheet: equipment, boundaries, tagged lines.
//!
//! The flowsheet carries the topology; this module places one ISO symbol per instance at the
//! editor's layout position (or a deterministic grid), routes each connection through
//! [`PnidDocument::connect`], and carries the line numbers. It does not invent instruments,
//! control loops or sizes: the draughtsman adds those, and the report names what was left
//! out.

use std::collections::BTreeMap;

use azoth_process::flowsheet::{Flowsheet, split_endpoint};
use serde::{Deserialize, Serialize};

use crate::error::PnidError;
use crate::flow;
use crate::mapping;
use crate::model::{ConnectOptions, Item, PnidDocument};
use crate::symbol;
use crate::tags;

/// An ISO A-series sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SheetSize {
    A4,
    A3,
    A2,
    A1,
    A0,
}

impl SheetSize {
    /// The sheet's width and height in millimetres.
    #[must_use]
    pub fn size(self) -> (f64, f64) {
        match self {
            Self::A4 => (297.0, 210.0),
            Self::A3 => (420.0, 297.0),
            Self::A2 => (594.0, 420.0),
            Self::A1 => (841.0, 594.0),
            Self::A0 => (1189.0, 841.0),
        }
    }

    /// The sheet's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::A2 => "A2",
            Self::A1 => "A1",
            Self::A0 => "A0",
        }
    }
}

/// What a first-cut drawing is given.
#[derive(Debug, Clone)]
pub struct FromFlowsheetOptions {
    pub sheet: SheetSize,
    pub title: String,
    pub drawing_no: String,
    pub revision: String,
    pub project: String,
    pub plant: String,
}

impl Default for FromFlowsheetOptions {
    fn default() -> Self {
        Self {
            sheet: SheetSize::A1,
            title: "Process flow diagram".to_string(),
            drawing_no: "PID-001".to_string(),
            revision: "A".to_string(),
            project: String::new(),
            plant: String::new(),
        }
    }
}

/// What the first cut could not place.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FromFlowsheetReport {
    /// Items placed.
    pub items: usize,
    /// Pipes connected.
    pub pipes: usize,
    /// Palette units with no symbol, with their instance ids.
    pub unmapped_units: Vec<String>,
    /// Connections whose endpoint was not placed.
    pub unplaced_connections: Vec<String>,
    /// Ports chosen by direction or by first available rather than by name.
    pub port_guesses: Vec<String>,
    /// Flowsheet instruments the first cut does not draw.
    pub instruments_not_drawn: Vec<String>,
    /// Everything else the draughtsman must resolve.
    pub warnings: Vec<String>,
}

impl FromFlowsheetReport {
    /// Whether every instance and connection was placed. Port guesses, lossy symbols and
    /// undrawn instruments are carried as work for the draughtsman, not as failures.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unmapped_units.is_empty() && self.unplaced_connections.is_empty()
    }
}

fn layout_positions(flowsheet: &Flowsheet) -> BTreeMap<String, (f64, f64)> {
    let mut positions = BTreeMap::new();
    if let Some(layout) = &flowsheet.layout {
        for (id, [x, y]) in &layout.instances {
            positions.insert(id.clone(), (*x, *y));
        }
        for (id, [x, y]) in &layout.inputs {
            positions.insert(id.clone(), (*x, *y));
        }
        for (id, [x, y]) in &layout.products {
            positions.insert(id.clone(), (*x, *y));
        }
    }
    positions
}

fn instance_positions(flowsheet: &Flowsheet) -> BTreeMap<String, (f64, f64)> {
    let given = layout_positions(flowsheet);
    let count = flowsheet.instances.len().max(1);
    let columns = (count as f64).sqrt().ceil() as usize;
    let mut out = BTreeMap::new();
    for (index, instance) in flowsheet.instances.iter().enumerate() {
        if let Some(position) = given.get(&instance.id) {
            out.insert(instance.id.clone(), *position);
        } else {
            let column = index % columns.max(1);
            let row = index / columns.max(1);
            out.insert(
                instance.id.clone(),
                (100.0 + column as f64 * 150.0, 80.0 + row as f64 * 110.0),
            );
        }
    }
    out
}

fn port_aliases(wanted: &str) -> &'static [&'static str] {
    let lower = wanted.to_ascii_lowercase();
    match lower.as_str() {
        "vapour" | "vapor" | "gas" | "overhead" => &["light", "gas", "vapour", "vapor", "overhead"],
        "liquid" | "oil" | "condensate" => &["heavy", "liquid", "oil", "bottoms"],
        "water" => &["water", "heavy", "bottoms"],
        "product" | "products" => &["product", "light", "overhead", "out", "discharge"],
        "feed" => &["feed", "in", "inlet"],
        "inlet" => &["in", "inlet", "suction", "feed"],
        "outlet" => &["out", "outlet", "discharge"],
        "vapour_product" | "vapor_product" | "gas_product" => &["out", "product"],
        other if other.ends_with("_out") => {
            if other.contains("liquid") || other.contains("water") || other.contains("oil") {
                &["bottoms", "heavy", "liquid", "out"]
            } else if other.contains("gas") || other.contains("vapour") {
                &["overhead", "light", "gas", "out"]
            } else {
                &["out", "overhead", "bottoms"]
            }
        }
        other if other.ends_with("_in") => &["feed", "reflux", "in", "suction"],
        _ => &[],
    }
}

fn choose_port(item: &Item, wanted: &str, role: &str) -> Option<(String, bool)> {
    if item.port(wanted).is_some() {
        return Some((wanted.to_string(), false));
    }
    for candidate in port_aliases(wanted) {
        if item.port(candidate).is_some() {
            return Some(((*candidate).to_string(), true));
        }
    }
    if let Some(port) = item
        .ports
        .iter()
        .find(|port| flow::port_role(item, &port.name) == Some(role))
    {
        return Some((port.name.clone(), true));
    }
    if role == "in" {
        if let Some(port) = item
            .ports
            .iter()
            .find(|port| flow::port_role(item, &port.name) != Some("out"))
        {
            return Some((port.name.clone(), true));
        }
    }
    item.ports.first().map(|port| (port.name.clone(), true))
}

/// Build a first-cut P&ID from a flowsheet.
///
/// # Errors
/// A symbol the mapping names but the symbol set does not have, or a title-block write the
/// model refuses.
pub fn from_flowsheet(
    flowsheet: &Flowsheet,
    options: &FromFlowsheetOptions,
) -> Result<(PnidDocument, FromFlowsheetReport), PnidError> {
    let (width, height) = options.sheet.size();
    let mut document = PnidDocument::blank();
    document.width = width;
    document.height = height;
    document.id = options.drawing_no.clone();
    document.title_block.drawing_no = options.drawing_no.clone();
    document.title_block.revision = options.revision.clone();
    document.title_block.title = options.title.clone();
    document.title_block.scale = "NTS".to_string();
    document.title_block.sheet = "1".to_string();
    if !options.project.is_empty() {
        document.title_block.project = options.project.clone();
    }
    if !options.plant.is_empty() {
        document.title_block.plant = options.plant.clone();
    }

    let mut report = FromFlowsheetReport::default();
    let positions = instance_positions(flowsheet);
    // numerics-ok: the paired min/max fold identities; an empty set gives a negative span
    // that `.max(1.0)` restores, and nothing is placed from it.
    let min_x = positions.values().map(|(x, _)| *x).fold(f64::MAX, f64::min);
    let max_x = positions.values().map(|(x, _)| *x).fold(f64::MIN, f64::max);
    let min_y = positions.values().map(|(_, y)| *y).fold(f64::MAX, f64::min);
    let max_y = positions.values().map(|(_, y)| *y).fold(f64::MIN, f64::max);
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let left = 30.0;
    let right = width - 30.0;
    let top = height - 80.0;
    let bottom = 60.0;
    let scale = ((right - left) / span_x)
        .min((top - bottom) / span_y)
        .clamp(0.05, 1.0);
    let place = |(x, y): (f64, f64)| (left + (x - min_x) * scale, top - (y - min_y) * scale);

    let mut instances: BTreeMap<String, String> = BTreeMap::new();
    for instance in &flowsheet.instances {
        let Some(row) = mapping::for_azoth(&instance.unit) else {
            report
                .unmapped_units
                .push(format!("{} ({})", instance.id, instance.unit));
            continue;
        };
        if symbol::get(row.symbol).is_none() {
            report.unmapped_units.push(format!(
                "{} ({} -> {})",
                instance.id, instance.unit, row.symbol
            ));
            continue;
        }
        let tag = tags::next_tag(&document, row.symbol, false)
            .unwrap_or_else(|| instance.id.to_uppercase());
        let mut at = positions
            .get(&instance.id)
            .copied()
            .map_or((left, top), place);
        at.0 = at.0.clamp(left, right);
        at.1 = at.1.clamp(bottom, top);
        let item = document.place(row.symbol, at.0, at.1, Some(&tag), 0.0)?;
        let id = item.id.clone();
        item.attrs
            .insert("instance".to_string(), instance.id.clone());
        item.attrs
            .insert("unit_op".to_string(), instance.unit.clone());
        instances.insert(instance.id.clone(), id);
        report.items += 1;
    }

    let mut boundary: BTreeMap<String, String> = BTreeMap::new();
    let feeds: Vec<&str> = flowsheet.input_names().collect();
    let products: Vec<&str> = flowsheet.products.iter().map(String::as_str).collect();
    let feed_step = if feeds.len() > 1 {
        (top - bottom) / (feeds.len() - 1) as f64
    } else {
        0.0
    };
    for (index, name) in feeds.iter().enumerate() {
        let y = top - index as f64 * feed_step;
        let item = document.place(
            "FlowInPipeOffPageConnector",
            left - 12.0,
            y,
            Some(name),
            0.0,
        )?;
        item.attrs.insert("boundary".to_string(), "in".to_string());
        boundary.insert((*name).to_string(), item.id.clone());
        report.items += 1;
    }
    let product_step = if products.len() > 1 {
        (top - bottom) / (products.len() - 1) as f64
    } else {
        0.0
    };
    for (index, name) in products.iter().enumerate() {
        let y = top - index as f64 * product_step;
        let item = document.place(
            "FlowOutPipeOffPageConnector",
            right + 12.0,
            y,
            Some(name),
            0.0,
        )?;
        item.attrs.insert("boundary".to_string(), "out".to_string());
        boundary.insert((*name).to_string(), item.id.clone());
        report.items += 1;
    }

    let mut edges: Vec<(String, Option<String>)> = flowsheet
        .connections
        .iter()
        .map(|connection| {
            (
                format!("{} -> {}", connection.from, connection.to),
                connection.line.clone(),
            )
        })
        .collect();
    for recycle in &flowsheet.recycles {
        edges.push((
            format!("{} -> {}", recycle.from, recycle.to),
            Some(recycle.stream.clone()),
        ));
    }

    for (description, line) in edges {
        let (from, to) = description
            .split_once(" -> ")
            .map_or((description.as_str(), ""), |pair| pair);
        let Some((from_item, from_port)) =
            endpoint(&document, &instances, &boundary, from, "out", &mut report)
        else {
            report.unplaced_connections.push(description.clone());
            continue;
        };
        let Some((to_item, to_port)) =
            endpoint(&document, &instances, &boundary, to, "in", &mut report)
        else {
            report.unplaced_connections.push(description.clone());
            continue;
        };
        let options = ConnectOptions {
            line_number: line,
            ..Default::default()
        };
        match document.connect(&from_item, &from_port, &to_item, &to_port, &options) {
            Ok(pipe) => {
                pipe.attrs
                    .insert("from_endpoint".to_string(), from.to_string());
                pipe.attrs.insert("to_endpoint".to_string(), to.to_string());
                report.pipes += 1;
            }
            Err(error) => report.warnings.push(format!("{description}: {error}")),
        }
    }

    for instrument in &flowsheet.instruments {
        report.instruments_not_drawn.push(instrument.id.clone());
    }
    for row in mapping::UNIT_SYMBOLS {
        if row.disposition != "faithful"
            && flowsheet.instances.iter().any(|i| i.unit == row.azoth_id)
        {
            report
                .warnings
                .push(format!("{}: {}", row.azoth_id, row.note));
        }
    }
    Ok((document, report))
}

fn endpoint(
    document: &PnidDocument,
    instances: &BTreeMap<String, String>,
    boundary: &BTreeMap<String, String>,
    endpoint: &str,
    role: &str,
    report: &mut FromFlowsheetReport,
) -> Option<(String, String)> {
    let (item_id, wanted) = if let Some((instance, port, _)) = split_endpoint(endpoint) {
        (instances.get(instance)?, port)
    } else {
        (
            boundary.get(endpoint)?,
            if role == "out" { "out" } else { "in" },
        )
    };
    let item = document.get(item_id)?;
    let (port, guessed) = choose_port(item, wanted, role)?;
    if guessed {
        report
            .port_guesses
            .push(format!("{endpoint}: {wanted} -> {port}"));
    }
    Some((item_id.clone(), port))
}
