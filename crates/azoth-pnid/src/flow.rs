//! Which way the fluid goes in each pipe, and what is installed against it.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/flow.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Direction is read from the ends that cannot be wrong — an off-page
//! connector, a pump's suction and discharge, a vessel's inlet and outlet —
//! and carried along the line through anything with two ends. Valves are not
//! trusted as evidence; they are what is being checked.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Item, PnidDocument};
use crate::symbol::{self, SymbolKind};

/// A nozzle attribute that says which way the fluid crosses it.
pub const FLOW_KEY: &str = "FlowDirection";

/// 'out' if the fluid leaves through this port, 'in' if it enters, `None`
/// when the name does not say (a tee's ends, a hand-added nozzle).
#[must_use]
pub fn port_role(item: &Item, port_name: &str) -> Option<&'static str> {
    if item.dexpi_class == "PipeTee" {
        return None;
    }
    if let Some(marked) = item
        .ports
        .iter()
        .find(|port| port.name == port_name)
        .and_then(|port| port.attrs.get(FLOW_KEY))
    {
        if marked == "in" || marked == "out" {
            return Some(if marked == "in" { "in" } else { "out" });
        }
    }
    if matches!(
        port_name,
        "out" | "discharge" | "overhead" | "bottoms" | "vent" | "drain"
    ) || port_name.ends_with("_out")
    {
        return Some("out");
    }
    if matches!(
        port_name,
        "in" | "suction" | "feed" | "reflux" | "reboiler_return"
    ) || port_name.ends_with("_in")
    {
        return Some("in");
    }
    None
}

/// A one-way component. A gate valve can be turned round; a check valve cannot.
#[must_use]
pub fn directional(item: &Item) -> bool {
    let Some(spec) = symbol::get(&item.dexpi_class) else {
        return false;
    };
    let names: BTreeSet<&str> = spec.ports.iter().map(|port| port.name).collect();
    if spec.kind != SymbolKind::PipingComponent || !names.contains("in") || !names.contains("out") {
        return false;
    }
    [
        "CheckValve",
        "SafetyValve",
        "RuptureDisc",
        "FlowMeasuringElement",
        "FlowMeter",
        "FlowNozzle",
        "VenturiTube",
        "SteamTrap",
        "Strainer",
    ]
    .iter()
    .any(|needle| item.dexpi_class.contains(needle))
        || item.dexpi_class.ends_with("Filter")
}

/// An end whose port names can be believed.
fn anchor(item: &Item) -> bool {
    matches!(item.kind, SymbolKind::Equipment | SymbolKind::OffPage) || item.dexpi_class == "Funnel"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    From,
    To,
}

fn enters(flow: &BTreeMap<String, i32>, pipe_id: &str, end: End) -> Option<i32> {
    flow.get(pipe_id)
        .map(|value| if end == End::To { *value } else { -*value })
}

fn settle(
    flow: &mut BTreeMap<String, i32>,
    clash: &mut BTreeSet<String>,
    pipe_id: &str,
    end: End,
    into: bool,
) -> bool {
    let want = if into { 1 } else { -1 } * if end == End::To { 1 } else { -1 };
    if clash.contains(pipe_id) {
        return false;
    }
    match flow.get(pipe_id).copied() {
        None => {
            flow.insert(pipe_id.to_string(), want);
            true
        }
        Some(have) if have != want => {
            clash.insert(pipe_id.to_string());
            flow.remove(pipe_id);
            false
        }
        Some(_) => false,
    }
}

/// The flow in each pipe it can be worked out for, and the pipes the anchors
/// disagree on.
#[must_use]
pub fn infer(document: &PnidDocument) -> (BTreeMap<String, i32>, BTreeSet<String>) {
    let items: BTreeMap<&str, &Item> = document
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    let mut at: BTreeMap<&str, Vec<(&str, End)>> = BTreeMap::new();
    for pipe in &document.pipes {
        at.entry(pipe.from_item.as_str())
            .or_default()
            .push((pipe.id.as_str(), End::From));
        at.entry(pipe.to_item.as_str())
            .or_default()
            .push((pipe.id.as_str(), End::To));
    }
    let mut flow = BTreeMap::new();
    let mut clash = BTreeSet::new();
    for pipe in &document.pipes {
        for (end, item_id, port) in [
            (End::From, &pipe.from_item, &pipe.from_port),
            (End::To, &pipe.to_item, &pipe.to_port),
        ] {
            let Some(item) = items.get(item_id.as_str()) else {
                continue;
            };
            if !anchor(item) {
                continue;
            }
            if let Some(role) = port_role(item, port) {
                settle(&mut flow, &mut clash, &pipe.id, end, role == "in");
            }
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for (item_id, ends) in &at {
            let Some(item) = items.get(item_id) else {
                continue;
            };
            if item.kind != SymbolKind::PipingComponent || anchor(item) {
                continue;
            }
            let known: Vec<(&str, End, Option<i32>)> = ends
                .iter()
                .map(|(pipe_id, end)| (*pipe_id, *end, enters(&flow, pipe_id, *end)))
                .collect();
            let open: Vec<(&str, End)> = known
                .iter()
                .filter(|(pipe_id, _, direction)| direction.is_none() && !clash.contains(*pipe_id))
                .map(|(pipe_id, end, _)| (*pipe_id, *end))
                .collect();
            let got: Vec<i32> = known
                .iter()
                .filter_map(|(_, _, direction)| *direction)
                .collect();
            let pair = ends.len() == 2 && open.len() == 1 && got.len() == 1;
            let tee = ends.len() >= 3
                && open.len() == 1
                && got.len() == ends.len() - 1
                && got.iter().copied().collect::<BTreeSet<_>>().len() == 1;
            if pair || tee {
                let (pipe_id, end) = open[0];
                changed |= settle(&mut flow, &mut clash, pipe_id, end, got[0] < 0);
            }
        }
    }
    (flow, clash)
}

fn sides(document: &PnidDocument, item: &Item) -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let items: BTreeMap<&str, &Item> = document
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    let mut at: BTreeMap<&str, Vec<(&str, &str, &str)>> = BTreeMap::new();
    for pipe in &document.pipes {
        at.entry(pipe.from_item.as_str()).or_default().push((
            pipe.from_port.as_str(),
            pipe.to_item.as_str(),
            pipe.to_port.as_str(),
        ));
        at.entry(pipe.to_item.as_str()).or_default().push((
            pipe.to_port.as_str(),
            pipe.from_item.as_str(),
            pipe.from_port.as_str(),
        ));
    }
    let mut out = BTreeMap::new();
    for start in ["in", "out"] {
        let mut found: BTreeSet<&'static str> = BTreeSet::new();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        seen.insert(item.id.as_str());
        let mut todo: Vec<(&str, &str)> = at
            .get(item.id.as_str())
            .map(|ends| {
                ends.iter()
                    .filter(|(port, _, _)| *port == start)
                    .map(|(_, other, other_port)| (*other, *other_port))
                    .collect()
            })
            .unwrap_or_default();
        while let Some((other, other_port)) = todo.pop() {
            if seen.contains(other) {
                continue;
            }
            let Some(other_item) = items.get(other) else {
                continue;
            };
            if anchor(other_item) {
                if let Some(role) = port_role(other_item, other_port) {
                    found.insert(if role == "out" { "source" } else { "sink" });
                }
                continue;
            }
            seen.insert(other);
            if directional(other_item) {
                continue;
            }
            if let Some(ends) = at.get(other) {
                todo.extend(
                    ends.iter()
                        .filter(|(port, _, _)| *port != other_port)
                        .map(|(_, next, next_port)| (*next, *next_port)),
                );
            }
        }
        out.insert(if start == "in" { "in" } else { "out" }, found);
    }
    out
}

fn into(sides: &BTreeMap<&'static str, BTreeSet<&'static str>>) -> Option<&'static str> {
    let a = sides.get("in")?;
    let b = sides.get("out")?;
    if (a.len() == 1 && a.contains("source") && b.contains("sink"))
        || (b.len() == 1 && b.contains("sink") && a.contains("source"))
    {
        return Some("in");
    }
    if (b.len() == 1 && b.contains("source") && a.contains("sink"))
        || (a.len() == 1 && a.contains("sink") && b.contains("source"))
    {
        return Some("out");
    }
    None
}

/// One-way components installed against the flow: `(item id, line number)`.
#[must_use]
pub fn backwards(
    document: &PnidDocument,
    flow: Option<&BTreeMap<String, i32>>,
) -> Vec<(String, String)> {
    let owned;
    let flow = match flow {
        Some(flow) => flow,
        None => {
            owned = infer(document).0;
            &owned
        }
    };
    let mut by_pipe: BTreeMap<&str, bool> = BTreeMap::new();
    let mut line: BTreeMap<&str, &str> = BTreeMap::new();
    for pipe in &document.pipes {
        let direction = flow.get(&pipe.id).copied();
        for (end, item_id, port) in [
            (End::From, pipe.from_item.as_str(), pipe.from_port.as_str()),
            (End::To, pipe.to_item.as_str(), pipe.to_port.as_str()),
        ] {
            if port == "in" || port == "out" {
                line.entry(item_id)
                    .or_insert(pipe.line_number.as_deref().unwrap_or(""));
            }
            let Some(direction) = direction else {
                continue;
            };
            if port != "in" && port != "out" {
                continue;
            }
            let into = (direction > 0) == (end == End::To);
            by_pipe.entry(item_id).or_insert(into != (port == "in"));
        }
    }
    let mut out = Vec::new();
    for item in &document.items {
        if !directional(item) {
            continue;
        }
        let came = into(&sides(document, item));
        let by_ends = came.map(|came| came == "out");
        let mut votes = BTreeSet::new();
        if let Some(value) = by_pipe.get(item.id.as_str()) {
            votes.insert(*value);
        }
        if let Some(value) = by_ends {
            votes.insert(value);
        }
        if votes.len() == 1 && votes.contains(&true) {
            out.push((
                item.id.clone(),
                line.get(item.id.as_str())
                    .copied()
                    .unwrap_or("")
                    .to_string(),
            ));
        }
    }
    out
}

/// Pipes drawn the opposite way to the fluid: their arrows point back.
#[must_use]
pub fn against_flow(document: &PnidDocument, flow: Option<&BTreeMap<String, i32>>) -> Vec<String> {
    let owned;
    let flow = match flow {
        Some(flow) => flow,
        None => {
            owned = infer(document).0;
            &owned
        }
    };
    document
        .pipes
        .iter()
        .filter(|pipe| flow.get(&pipe.id) == Some(&-1))
        .map(|pipe| pipe.id.clone())
        .collect()
}
