//! The ISO sheet against OpenPnID's captured primitives.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;
use std::path::Path;

use azoth_pnid::model::TitleBlock;
use azoth_pnid::projection::{PlacedPrimitive, TextAnchor};
use azoth_pnid::sheet;
use azoth_pnid::wording::Lang;
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/sheet_frame.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("a capture is JSON")
}

fn title() -> TitleBlock {
    let mut revisions = Vec::new();
    for (rev, date, note) in [
        ("A", "2026-01-01", "Issued for design"),
        ("B", "2026-02-01", "Instrumentation added"),
    ] {
        let mut row = BTreeMap::new();
        row.insert("rev".to_string(), rev.to_string());
        row.insert("date".to_string(), date.to_string());
        row.insert("note".to_string(), note.to_string());
        row.insert("by".to_string(), "PM".to_string());
        revisions.push(row);
    }
    TitleBlock {
        owner: "Azoth".to_string(),
        project: "OpenPnID port".to_string(),
        project_no: "PRJ-101".to_string(),
        plant: "Unit 100".to_string(),
        title: "Demo P&ID".to_string(),
        drawing_no: "PID-001".to_string(),
        revision: "B".to_string(),
        scale: "1:100".to_string(),
        date: "1970-01-01".to_string(),
        sheet: "1/2".to_string(),
        designer: "PM".to_string(),
        checker: "QA".to_string(),
        reviewer: "RV".to_string(),
        approver: "AP".to_string(),
        revisions,
    }
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-9
}

fn point(value: &Value) -> (f64, f64) {
    (number(&value[0]), number(&value[1]))
}

fn anchor(value: Option<&Value>) -> TextAnchor {
    match value.and_then(Value::as_str) {
        Some("start") => TextAnchor::Start,
        Some("end") => TextAnchor::End,
        _ => TextAnchor::Middle,
    }
}

fn assert_primitive(ours: &PlacedPrimitive, expected: &Value, size: &str, index: usize) {
    let kind = expected["type"].as_str().expect("a type");
    match (kind, ours) {
        (
            "line",
            PlacedPrimitive::Polyline {
                points,
                width,
                fill,
            },
        ) => {
            let expected_points = expected["points"].as_array().expect("points");
            assert_eq!(points.len(), expected_points.len(), "{size}[{index}]");
            for (ours_point, expected) in points.iter().zip(expected_points) {
                let (x, y) = point(expected);
                assert!(close(ours_point.x, x), "{size}[{index}] x");
                assert!(close(ours_point.y, y), "{size}[{index}] y");
            }
            assert!(
                close(*width, number(&expected["width"])),
                "{size}[{index}] width"
            );
            assert!(fill.is_none(), "{size}[{index}] line fill");
        }
        (
            "text",
            PlacedPrimitive::Text {
                at,
                text,
                height,
                rotation,
                anchor: ours_anchor,
                bold,
            },
        ) => {
            let (x, y) = point(&expected["at"]);
            assert!(close(at.x, x), "{size}[{index}] text x");
            assert!(close(at.y, y), "{size}[{index}] text y");
            assert_eq!(
                text.as_str(),
                expected["s"].as_str().expect("text"),
                "{size}[{index}]"
            );
            assert!(
                close(*height, number(&expected["size"])),
                "{size}[{index}] size"
            );
            assert_eq!(*rotation, 0.0);
            assert_eq!(
                *ours_anchor,
                anchor(expected.get("anchor")),
                "{size}[{index}] anchor"
            );
            assert_eq!(
                *bold,
                expected["bold"].as_bool().unwrap_or(false),
                "{size}[{index}] bold"
            );
        }
        (_, other) => panic!("{size}[{index}]: unexpected {other:?} for {kind}"),
    }
}

#[test]
fn the_sheet_primitives_are_the_captured_ones() {
    let capture = capture();
    let title = title();
    for (size, entry) in capture["sizes"].as_object().expect("sizes") {
        let width = number(&entry["width"]);
        let height = number(&entry["height"]);
        let expected = entry["primitives"].as_array().expect("primitives");
        let ours = sheet::primitives(width, height, &title, Lang::Zh);
        assert_eq!(ours.len(), expected.len(), "{size}");
        for (index, (ours, expected)) in ours.iter().zip(expected).enumerate() {
            assert_primitive(ours, expected, size, index);
        }
        for sample in entry["zones"].as_array().expect("zones") {
            let x = number(&sample[0]);
            let y = number(&sample[1]);
            let zone = sample[2].as_str().expect("a zone");
            assert_eq!(
                sheet::zone_of(x, y, width, height),
                zone,
                "{size} at {x},{y}"
            );
        }
    }
}
