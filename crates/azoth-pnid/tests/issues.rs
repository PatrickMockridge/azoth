//! Every authoring check against OpenPnID's captured issue sheets.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::issues;
use azoth_pnid::model::{ConnectOptions, PnidDocument};
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/issues_all.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("a capture is JSON")
}

fn blank() -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    document
}

fn connect(document: &mut PnidDocument, from: &str, from_port: &str, to: &str, to_port: &str) {
    document
        .connect(
            from,
            from_port,
            to,
            to_port,
            &ConnectOptions {
                line_number: Some("L-301".to_string()),
                ..ConnectOptions::default()
            },
        )
        .unwrap();
}

fn scenarios() -> Vec<(&'static str, PnidDocument)> {
    let mut rows = Vec::new();

    let mut document = blank();
    document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    rows.push(("open_port", document));

    let mut document = blank();
    document
        .place("ControlledActuator", 100.0, 150.0, Some("YC-101"), 0.0)
        .unwrap();
    rows.push(("actuator_unattached", document));

    let mut document = blank();
    document
        .place(
            "FlowInSignalOffPageConnector",
            100.0,
            150.0,
            Some("SC-101"),
            0.0,
        )
        .unwrap();
    rows.push(("signal_connector_dangling", document));

    let mut document = blank();
    document
        .add_bubble(
            "IS-101",
            "I",
            "S",
            100.0,
            150.0,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("interlock"),
        )
        .unwrap();
    rows.push(("interlock_without_input", document));

    let mut document = blank();
    document
        .add_bubble(
            "FT-101", "F", "T", 80.0, 180.0, None, None, None, None, None, None, None,
        )
        .unwrap();
    document
        .add_bubble(
            "IS-102",
            "I",
            "S",
            100.0,
            150.0,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("interlock"),
        )
        .unwrap();
    document.add_signal("FT-101", "IS-102").unwrap();
    rows.push(("interlock_without_output", document));

    let mut document = blank();
    document.add_trip("停泵 P-101", 100.0, 150.0).unwrap();
    rows.push(("trip_without_input", document));

    let mut document = blank();
    let pump = document
        .place("CentrifugalPump", 80.0, 150.0, Some("P-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let check = document
        .place("SwingCheckValve", 160.0, 150.0, Some("CV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let tank = document
        .place("Tank", 260.0, 150.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    connect(&mut document, &pump, "discharge", &check, "out");
    connect(&mut document, &check, "in", &tank, "in");
    rows.push(("installed_backwards", document));

    let mut document = blank();
    let pump = document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let valve = document
        .place("BallValve", 160.0, 150.0, Some("XV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let tank = document
        .place("Tank", 240.0, 150.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    connect(&mut document, &pump, "discharge", &valve, "in");
    connect(&mut document, &valve, "out", &tank, "in");
    let first = document.pipes[0].id.clone();
    document.reverse(&first).unwrap();
    rows.push(("pipes_against_flow", document));

    let mut document = blank();
    let item = document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    item.x = -50.0;
    item.y = -50.0;
    rows.push(("off_sheet", document));

    let mut document = blank();
    let a = document
        .place("Tank", 100.0, 100.0, Some("T-301"), 0.0)
        .unwrap()
        .id
        .clone();
    let b = document
        .place("Tank", 200.0, 200.0, Some("T-302"), 0.0)
        .unwrap()
        .id
        .clone();
    let c = document
        .place("Tank", 100.0, 200.0, Some("T-303"), 0.0)
        .unwrap()
        .id
        .clone();
    let d = document
        .place("Tank", 200.0, 100.0, Some("T-304"), 0.0)
        .unwrap()
        .id
        .clone();
    connect(&mut document, &a, "in", &b, "in");
    connect(&mut document, &c, "in", &d, "in");
    document.pipes[0].route_points = Some(vec![[100.0, 100.0], [200.0, 200.0]]);
    document.pipes[1].route_points = Some(vec![[100.0, 200.0], [200.0, 100.0]]);
    rows.push(("crossing_without_jump", document));

    let mut document = blank();
    document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    rows.push(("no_piping", document));

    rows
}

#[test]
fn every_issue_kind_is_the_captured_one() {
    let capture = capture();
    let expected = capture["scenarios"].as_object().expect("scenarios");
    let mut kinds = std::collections::BTreeSet::new();
    for (name, document) in scenarios() {
        for issue in issues::issues(&document) {
            kinds.insert(issue.kind);
        }
        let rows = issues::issues(&document);
        let ours: Vec<(String, Option<String>, Option<String>, Option<String>)> = rows
            .iter()
            .map(|issue| {
                (
                    issue.kind.clone(),
                    issue.item.clone(),
                    issue.port.clone(),
                    issue.other.clone(),
                )
            })
            .collect();
        let expected: Vec<(String, Option<String>, Option<String>, Option<String>)> = expected
            [name]
            .as_array()
            .unwrap_or_else(|| panic!("no capture for {name}"))
            .iter()
            .map(|issue| {
                (
                    issue["kind"].as_str().unwrap().to_string(),
                    issue["item"].as_str().map(str::to_string),
                    issue["port"].as_str().map(str::to_string),
                    issue["other"].as_str().map(str::to_string),
                )
            })
            .collect();
        assert_eq!(ours, expected, "{name}");
    }
    let expected_kinds: std::collections::BTreeSet<String> = capture["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind.as_str().unwrap().to_string())
        .collect();
    let ours: std::collections::BTreeSet<String> = kinds.into_iter().collect();
    assert_eq!(ours, expected_kinds);
}
