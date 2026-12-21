//! The authoring checks: every gap OpenPnID reports, in its order.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/model.py::Drawing.issues` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::flow;
use crate::layout;
use crate::model::PnidDocument;
use crate::symbol::SymbolKind;

/// One authoring finding. The detail is English; the kind and the ids are
/// what the capture compares.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    pub detail: String,
}

fn issue(
    kind: &str,
    item: Option<String>,
    port: Option<String>,
    other: Option<String>,
    detail: String,
) -> Issue {
    Issue {
        kind: kind.to_string(),
        item,
        port,
        other,
        detail,
    }
}

/// Every authoring gap on the sheet, in `Drawing.issues`' order.
#[must_use]
pub fn issues(document: &PnidDocument) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    for pipe in &document.pipes {
        used.insert((pipe.from_item.clone(), pipe.from_port.clone()));
        used.insert((pipe.to_item.clone(), pipe.to_port.clone()));
    }
    for bubble in &document.bubbles {
        if let (Some(item), Some(port)) = (&bubble.attached_to, &bubble.attached_port) {
            used.insert((item.clone(), port.clone()));
        }
    }
    for item in &document.items {
        let tee_done = item.dexpi_class == "PipeTee"
            && item
                .ports
                .iter()
                .filter(|port| used.contains(&(item.id.clone(), port.name.clone())))
                .count()
                >= 3;
        for port in &item.ports {
            if port.nozzle_class.as_deref() == Some("AccessNozzle") || tee_done {
                continue;
            }
            if !used.contains(&(item.id.clone(), port.name.clone())) {
                out.push(issue(
                    "open_port",
                    Some(item.id.clone()),
                    Some(port.name.clone()),
                    None,
                    format!(
                        "{}.{} is not connected",
                        item.tag.as_deref().unwrap_or(item.id.as_str()),
                        port.name
                    ),
                ));
            }
        }
    }

    let legend = document.meta_attrs.get("azoth.legend").map(String::as_str) == Some("true");
    let attached: BTreeSet<&str> = document
        .actuations
        .iter()
        .map(|actuation| actuation.actuator.as_str())
        .collect();
    for item in &document.items {
        if !legend && item.kind == SymbolKind::Actuator && !attached.contains(item.id.as_str()) {
            out.push(issue(
                "actuator_unattached",
                Some(item.id.clone()),
                None,
                None,
                format!(
                    "{} has no valve",
                    item.tag.as_deref().unwrap_or(item.id.as_str())
                ),
            ));
        }
    }

    let mut signalled: BTreeSet<&str> = BTreeSet::new();
    for bubble in &document.bubbles {
        if let Some(target) = &bubble.signal_to {
            signalled.insert(target.as_str());
        }
        if let Some(target) = &bubble.attached_to {
            signalled.insert(target.as_str());
        }
    }
    for signal in &document.signals {
        signalled.insert(signal.source.as_str());
        signalled.insert(signal.target.as_str());
    }
    for item in &document.items {
        if !legend
            && (item.dexpi_class == "FlowInSignalOffPageConnector"
                || item.dexpi_class == "FlowOutSignalOffPageConnector")
            && !signalled.contains(item.id.as_str())
        {
            out.push(issue(
                "signal_connector_dangling",
                Some(item.id.clone()),
                None,
                None,
                format!(
                    "{} carries no instrument signal",
                    item.tag.as_deref().unwrap_or(item.id.as_str())
                ),
            ));
        }
    }

    let inputs: BTreeSet<&str> = document
        .signals
        .iter()
        .map(|signal| signal.target.as_str())
        .collect();
    let mut outputs: BTreeSet<&str> = document
        .signals
        .iter()
        .map(|signal| signal.source.as_str())
        .collect();
    outputs.extend(
        document
            .bubbles
            .iter()
            .filter_map(|bubble| bubble.signal_to.as_deref()),
    );
    for bubble in &document.bubbles {
        if !bubble.interlock() {
            continue;
        }
        if !inputs.contains(bubble.id.as_str()) && bubble.attached_to.is_none() {
            out.push(issue(
                "interlock_without_input",
                Some(bubble.id.clone()),
                None,
                None,
                format!("interlock {} has no input", bubble.tag),
            ));
        }
        if !outputs.contains(bubble.id.as_str()) {
            out.push(issue(
                "interlock_without_output",
                Some(bubble.id.clone()),
                None,
                None,
                format!("interlock {} has no output", bubble.tag),
            ));
        }
    }
    for trip in &document.trips {
        if !inputs.contains(trip.id.as_str()) {
            out.push(issue(
                "trip_without_input",
                Some(trip.id.clone()),
                None,
                None,
                format!("electrical action `{}` has no driver", trip.text),
            ));
        }
    }

    let (flow_map, _) = flow::infer(document);
    let names: std::collections::BTreeMap<&str, &str> = document
        .items
        .iter()
        .map(|item| {
            (
                item.id.as_str(),
                item.tag.as_deref().unwrap_or(item.id.as_str()),
            )
        })
        .collect();
    for (item, line) in flow::backwards(document, Some(&flow_map)) {
        out.push(issue(
            "installed_backwards",
            Some(item.clone()),
            None,
            None,
            format!(
                "{} is installed backwards ({})",
                names.get(item.as_str()).copied().unwrap_or(item.as_str()),
                if line.is_empty() {
                    "no line number"
                } else {
                    line.as_str()
                }
            ),
        ));
    }
    let back = flow::against_flow(document, Some(&flow_map));
    if !back.is_empty() {
        out.push(issue(
            "pipes_against_flow",
            Some(back[0].clone()),
            None,
            None,
            format!("{} pipe(s) drawn against the flow", back.len()),
        ));
    }

    let riding: BTreeSet<&str> = document
        .actuations
        .iter()
        .map(|actuation| actuation.actuator.as_str())
        .collect();
    let mut placed: Vec<(&str, &str, f64, f64)> = Vec::new();
    for item in &document.items {
        if !riding.contains(item.id.as_str()) {
            placed.push((
                item.id.as_str(),
                item.tag.as_deref().unwrap_or(item.id.as_str()),
                item.x,
                item.y,
            ));
        }
    }
    for bubble in &document.bubbles {
        placed.push((bubble.id.as_str(), bubble.tag.as_str(), bubble.x, bubble.y));
    }
    for note in &document.notes {
        placed.push((note.id.as_str(), "Note", note.x, note.y));
    }
    for trip in &document.trips {
        placed.push((trip.id.as_str(), trip.text.as_str(), trip.x, trip.y));
    }
    let off: Vec<(&str, &str)> = placed
        .into_iter()
        .filter(|(_, _, x, y)| {
            !(0.0..=document.width).contains(x) || !(0.0..=document.height).contains(y)
        })
        .map(|(id, name, _, _)| (id, name))
        .collect();
    if let Some((id, _)) = off.first() {
        out.push(issue(
            "off_sheet",
            Some((*id).to_string()),
            None,
            None,
            format!("{} object(s) are off the paper", off.len()),
        ));
    }

    for (a, b, point) in layout::unbridged_crossings(document) {
        out.push(issue(
            "crossing_without_jump",
            Some(a),
            None,
            Some(b),
            format!(
                "two lines cross without a jump at ({:.0}, {:.0})",
                point.0, point.1
            ),
        ));
    }

    if !legend && document.pipes.is_empty() {
        out.push(issue(
            "no_piping",
            None,
            None,
            None,
            "there are no pipes yet".to_string(),
        ));
    }
    out
}
