//! The drawing against its flowsheet: what is missing, extra or untagged.
//!
//! This is the drawing checker's objective evidence. It compares the instances the flowsheet
//! declares with the items the drawing carries (through the `instance` attribute the first
//! cut writes), and the line numbers the connections declare with the pipes the drawing
//! carries. It does not judge the process design.

use std::collections::{BTreeMap, BTreeSet};

use azoth_process::flowsheet::Flowsheet;
use serde::Serialize;

use crate::model::PnidDocument;

/// What the drawing and the flowsheet do not agree on.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReconcileReport {
    /// Flowsheet instances with no item on the drawing.
    pub missing_instances: Vec<String>,
    /// Items whose `instance` attribute names no flowsheet instance.
    pub extra_instances: Vec<String>,
    /// Connection lines with no pipe on the drawing.
    pub missing_lines: Vec<String>,
    /// Pipes whose line number names no connection.
    pub extra_lines: Vec<String>,
    /// Items with no tag.
    pub untagged_items: Vec<String>,
    /// Tags that appear on more than one item.
    pub duplicate_tags: Vec<String>,
}

impl ReconcileReport {
    /// Whether every model item and line has a drawing counterpart.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.missing_instances.is_empty()
            && self.extra_instances.is_empty()
            && self.missing_lines.is_empty()
            && self.extra_lines.is_empty()
            && self.untagged_items.is_empty()
            && self.duplicate_tags.is_empty()
    }
}

/// Compare one drawing with one flowsheet.
#[must_use]
pub fn reconcile(document: &PnidDocument, flowsheet: &Flowsheet) -> ReconcileReport {
    let mut report = ReconcileReport::default();

    let expected_instances: BTreeSet<&str> = flowsheet
        .instances
        .iter()
        .map(|instance| instance.id.as_str())
        .collect();
    let mut drawn: BTreeMap<String, String> = BTreeMap::new();
    for item in &document.items {
        if let Some(instance) = item.attrs.get("instance") {
            drawn.insert(instance.clone(), item.id.clone());
        }
        if item.tag.is_none() {
            report.untagged_items.push(item.id.clone());
        }
    }
    let drawn_ids: BTreeSet<&str> = drawn.keys().map(String::as_str).collect();
    report.missing_instances = expected_instances
        .difference(&drawn_ids)
        .map(|id| (*id).to_string())
        .collect();
    report.extra_instances = drawn_ids
        .difference(&expected_instances)
        .map(|id| (*id).to_string())
        .collect();

    let expected_lines: BTreeSet<&str> = flowsheet
        .connections
        .iter()
        .filter_map(|connection| connection.line.as_deref())
        .chain(
            flowsheet
                .recycles
                .iter()
                .map(|recycle| recycle.stream.as_str()),
        )
        .collect();
    let drawn_lines: BTreeSet<&str> = document
        .pipes
        .iter()
        .filter_map(|pipe| pipe.line_number.as_deref())
        .collect();
    report.missing_lines = expected_lines
        .difference(&drawn_lines)
        .map(|line| (*line).to_string())
        .collect();
    report.extra_lines = drawn_lines
        .difference(&expected_lines)
        .map(|line| (*line).to_string())
        .collect();

    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for item in &document.items {
        if let Some(tag) = item.tag.as_deref() {
            *seen.entry(tag).or_default() += 1;
        }
    }
    report.duplicate_tags = seen
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(tag, _)| tag.to_string())
        .collect();
    report
}
