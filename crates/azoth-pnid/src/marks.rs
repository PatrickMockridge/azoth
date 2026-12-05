//! Pipe marks: flow arrows, insulation bands and slope.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/layout.py::pipe_marks` and
//! `openpnid/catalog.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::{LabelSpot, longest_run};
use crate::model::PnidDocument;

/// The closed list of utility fluids (`catalog.py::UTILITY_FLUIDS`).
pub const UTILITY_FLUIDS: &[&str] = &[
    "CW", "CWS", "CWR", "N2", "AIR", "IA", "PA", "LS", "MS", "HS", "ST", "COND", "BFW", "FW",
    "VENT", "DRN", "FL",
];

/// `catalog.py::is_process`: a line is process unless its fluid is a known
/// utility.
#[must_use]
pub fn is_process(fluid_code: Option<&str>) -> bool {
    fluid_code
        .map(|code| !UTILITY_FLUIDS.contains(&code.trim().to_uppercase().as_str()))
        .unwrap_or(true)
}

/// The nozzle symbol for a DEXPI nozzle class (`catalog.py::NOZZLE_CLASSES`).
#[must_use]
pub fn nozzle_symbol(nozzle_class: Option<&str>) -> &'static str {
    match nozzle_class {
        Some("AccessNozzle") => "manhole",
        _ => "nozzle",
    }
}

/// A thing drawn on a pipe (`layout.py::PipeMark`).
#[derive(Debug, Clone, PartialEq)]
pub struct PipeMark {
    pub kind: &'static str,
    pub symbol: &'static str,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub primary: bool,
}

fn at(segment: ((f64, f64), (f64, f64)), fraction: f64) -> (f64, f64, f64) {
    let ((x1, y1), (x2, y2)) = segment;
    (
        x1 + (x2 - x1) * fraction,
        y1 + (y2 - y1) * fraction,
        (y2 - y1).atan2(x2 - x1).to_degrees().rem_euclid(360.0),
    )
}

/// `layout.py::pipe_marks`: one flow arrow per line number on its longest run,
/// insulation at 0.66 and slope at 0.82 where the pipe says it has them.
#[must_use]
pub fn pipe_marks(
    drawing: &PnidDocument,
    lettered: &BTreeMap<String, LabelSpot>,
) -> BTreeMap<String, Vec<PipeMark>> {
    let routes = drawing.routes();
    let mut out = BTreeMap::new();
    for pipe in &drawing.pipes {
        let Some(points) = routes.get(&pipe.id) else {
            continue;
        };
        let (length, segment) = longest_run(points);
        let Some(segment) = segment else {
            continue;
        };
        if length < 18.0 {
            continue;
        }
        let mut marks = Vec::new();
        if lettered.contains_key(&pipe.id) {
            let (x, y, angle) = at(segment, 0.32);
            let primary = is_process(pipe.fluid_code.as_deref());
            marks.push(PipeMark {
                kind: "flow",
                symbol: if primary {
                    "direction_of_flow_shape_for_primary_segment"
                } else {
                    "direction_of_flow_shape_for_secondary_segment"
                },
                x,
                y,
                angle,
                primary,
            });
        }
        if pipe
            .insulation
            .as_deref()
            .is_some_and(|value| !value.is_empty())
        {
            let (x, y, angle) = at(segment, 0.66);
            marks.push(PipeMark {
                kind: "insulation",
                symbol: "piping_insulated",
                x,
                y,
                angle,
                primary: true,
            });
        }
        if pipe.slope.as_deref().is_some_and(|value| !value.is_empty()) {
            let (x, y, angle) = at(segment, 0.82);
            marks.push(PipeMark {
                kind: "slope",
                symbol: "slope",
                x,
                y,
                angle,
                primary: true,
            });
        }
        if !marks.is_empty() {
            out.insert(pipe.id.clone(), marks);
        }
    }
    out
}

/// The pipe ids that carry a flow arrow, for callers that only need the set.
#[must_use]
pub fn marked_pipes(
    drawing: &PnidDocument,
    lettered: &BTreeMap<String, LabelSpot>,
) -> BTreeSet<String> {
    pipe_marks(drawing, lettered).into_keys().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utilities_are_the_closed_list_and_everything_else_is_process() {
        assert!(!is_process(Some("CW")));
        assert!(!is_process(Some(" cws ")));
        assert!(is_process(Some("P")));
        assert!(is_process(None));
    }

    #[test]
    fn an_access_nozzle_is_a_manhole() {
        assert_eq!(nozzle_symbol(Some("AccessNozzle")), "manhole");
        assert_eq!(nozzle_symbol(Some("InstrumentNozzle")), "nozzle");
        assert_eq!(nozzle_symbol(None), "nozzle");
    }
}
