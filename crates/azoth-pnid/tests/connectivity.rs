//! Connections, insertion, branching, routing and flow against the captures.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::editor::Editor;
use azoth_pnid::model::PnidDocument;
use azoth_pnid::projection::DrawingView;
use serde_json::Value;

fn capture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures")
        .join(name);
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("a capture is JSON")
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-6
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn three() -> Editor {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    document
        .place("BallValve", 160.0, 150.0, Some("XV-101"), 0.0)
        .unwrap();
    document
        .place("Tank", 240.0, 150.0, Some("T-101"), 0.0)
        .unwrap();
    Editor::open(&document.to_toml().unwrap()).unwrap()
}

fn connected() -> Editor {
    let mut editor = three();
    editor
        .apply_json(
            r#"{"command":"connect","from_item":"CentrifugalPump-1","from_port":"discharge","to_item":"BallValve-1","to_port":"in","line_number":"L-101","fluid_code":"P","dn":"DN50","piping_class":"A1A"}"#,
        )
        .unwrap();
    editor
        .apply_json(
            r#"{"command":"connect","from_item":"BallValve-1","from_port":"out","to_item":"Tank-1","to_port":"in","line_number":"L-101","fluid_code":"P","dn":"DN50","piping_class":"A1A"}"#,
        )
        .unwrap();
    editor
}

fn assert_sheet(view: &DrawingView, expected: &Value) {
    let items = expected["items"].as_array().expect("items");
    assert_eq!(view.items.len(), items.len());
    for (item, row) in view.items.iter().zip(items) {
        assert_eq!(item.id, row["id"].as_str().unwrap());
        assert_eq!(item.dexpi_class, row["dexpi_class"].as_str().unwrap());
        assert_eq!(item.tag.as_deref(), row["tag"].as_str());
        assert!(close(item.x, number(&row["x"])), "{}", item.id);
        assert!(close(item.y, number(&row["y"])), "{}", item.id);
        assert!(
            close(item.rotation, number(&row["rotation"])),
            "{}",
            item.id
        );
        let bbox = row["bbox"].as_array().expect("bbox");
        assert!(close(item.bbox.min_x, number(&bbox[0])), "{}", item.id);
        assert!(close(item.bbox.min_y, number(&bbox[1])), "{}", item.id);
        assert!(close(item.bbox.max_x, number(&bbox[2])), "{}", item.id);
        assert!(close(item.bbox.max_y, number(&bbox[3])), "{}", item.id);
        let ports = row["ports"].as_array().expect("ports");
        for (port, expected) in item.ports.iter().zip(ports) {
            assert_eq!(port.name, expected["name"].as_str().unwrap());
            assert!(close(port.x, number(&expected["at"][0])), "{}", item.id);
            assert!(close(port.y, number(&expected["at"][1])), "{}", item.id);
            assert!(close(port.angle, number(&expected["angle"])), "{}", item.id);
        }
    }
    let pipes = expected["pipes"].as_array().expect("pipes");
    assert_eq!(view.pipes.len(), pipes.len());
    for (pipe, row) in view.pipes.iter().zip(pipes) {
        assert_eq!(pipe.id, row["id"].as_str().unwrap());
        assert_eq!(pipe.from_item, row["from_item"].as_str().unwrap());
        assert_eq!(pipe.from_port, row["from_port"].as_str().unwrap());
        assert_eq!(pipe.to_item, row["to_item"].as_str().unwrap());
        assert_eq!(pipe.to_port, row["to_port"].as_str().unwrap());
        assert_eq!(pipe.line_number.as_deref(), row["line_number"].as_str());
        let route = row["route"].as_array().expect("route");
        assert_eq!(pipe.route.len(), route.len(), "{}", pipe.id);
        for (point, expected) in pipe.route.iter().zip(route) {
            assert!(close(point.x, number(&expected[0])), "{}: x", pipe.id);
            assert!(close(point.y, number(&expected[1])), "{}: y", pipe.id);
        }
    }
}

#[test]
fn the_connected_sheet_is_the_captured_one() {
    let editor = connected();
    let envelope = editor.envelope(None).unwrap();
    assert_sheet(&envelope.drawing, &capture("sheet_connect.json"));
}

#[test]
fn inserting_a_valve_splits_the_line_as_captured() {
    let mut editor = connected();
    let envelope = editor
        .apply_json(
            r#"{"command":"insert_on_pipe","pipe":"PipingNetworkSystem-1","dexpi_class":"BallValve","x":130.0,"y":150.0,"tag":"XV-102"}"#,
        )
        .unwrap();
    assert_sheet(&envelope.drawing, &capture("sheet_insert.json"));
}

#[test]
fn the_detoured_route_is_the_captured_one() {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    document
        .place("CentrifugalPump", 60.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    document
        .place("Tank", 210.0, 150.0, Some("T-102"), 0.0)
        .unwrap();
    document
        .place("Tank", 360.0, 150.0, Some("T-101"), 0.0)
        .unwrap();
    document
        .connect(
            "CentrifugalPump-1",
            "discharge",
            "Tank-2",
            "in",
            &azoth_pnid::model::ConnectOptions {
                line_number: Some("L-201".to_string()),
                fluid_code: Some("P".to_string()),
                dn: Some("DN80".to_string()),
                piping_class: Some("A1A".to_string()),
                follow_flow: true,
                ..azoth_pnid::model::ConnectOptions::default()
            },
        )
        .unwrap();
    let editor = Editor::open(&document.to_toml().unwrap()).unwrap();
    let envelope = editor.envelope(None).unwrap();
    assert_sheet(&envelope.drawing, &capture("sheet_route.json"));
}

fn command_capture(name: &str) -> Value {
    capture("commands.json")["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("no capture for {name}"))["after"]
        .clone()
}

#[test]
fn a_pinned_route_and_a_reversed_line_are_captured() {
    let mut editor = connected();
    let envelope = editor
        .apply_json(
            r#"{"command":"set_route","pipe":"PipingNetworkSystem-1","points":[[100.0,150.0],[130.0,180.0],[160.0,150.0]]}"#,
        )
        .unwrap();
    assert_sheet(&envelope.drawing, &command_capture("set_route"));

    let mut editor = connected();
    let envelope = editor
        .apply_json(r#"{"command":"reverse","id":"PipingNetworkSystem-1"}"#)
        .unwrap();
    assert_sheet(&envelope.drawing, &command_capture("reverse"));
}

#[test]
fn flow_and_the_backwards_component_are_captured() {
    let capture = capture("sheet_flow.json");
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    document
        .place("CentrifugalPump", 80.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    document
        .place("SwingCheckValve", 160.0, 150.0, Some("CV-101"), 0.0)
        .unwrap();
    document
        .place("Tank", 260.0, 150.0, Some("T-101"), 0.0)
        .unwrap();
    let options = azoth_pnid::model::ConnectOptions {
        line_number: Some("L-301".to_string()),
        follow_flow: false,
        ..azoth_pnid::model::ConnectOptions::default()
    };
    document
        .connect(
            "CentrifugalPump-1",
            "discharge",
            "SwingCheckValve-1",
            "out",
            &options,
        )
        .unwrap();
    document
        .connect("SwingCheckValve-1", "in", "Tank-1", "in", &options)
        .unwrap();

    let (flow, unknown) = azoth_pnid::flow::infer(&document);
    assert_eq!(
        serde_json::to_value(&flow).unwrap(),
        capture["infer"]["flow"]
    );
    assert!(unknown.is_empty());
    assert_eq!(
        serde_json::to_value(azoth_pnid::flow::against_flow(&document, None)).unwrap(),
        capture["against_flow"]
    );
    assert_eq!(
        serde_json::to_value(azoth_pnid::flow::backwards(&document, None)).unwrap(),
        capture["backwards"]
    );

    let mut editor = Editor::open(&document.to_toml().unwrap()).unwrap();
    let before = editor.envelope(None).unwrap();
    assert_sheet(&before.drawing, &capture["before"]);
    let after = editor.apply_json(r#"{"command":"align_flow"}"#).unwrap();
    assert_eq!(
        serde_json::to_value(&after.outcome.unwrap().turned).unwrap(),
        capture["turned"]
    );
    assert_sheet(&after.drawing, &capture["after"]);
}

#[test]
fn branching_and_connecting_the_branch_are_captured() {
    let mut editor = connected();
    editor
        .apply_json(
            r#"{"command":"branch","pipe":"PipingNetworkSystem-1","x":130.0,"y":150.0,"tag":"TEE-101"}"#,
        )
        .unwrap();
    editor
        .apply_json(
            r#"{"command":"place","dexpi_class":"BallValve","x":130.0,"y":210.0,"tag":"XV-103"}"#,
        )
        .unwrap();
    let envelope = editor
        .apply_json(
            r#"{"command":"connect","from_item":"PipeTee-1","from_port":"c","to_item":"BallValve-2","to_port":"in","line_number":"L-102","fluid_code":"P","dn":"DN50","piping_class":"A1A"}"#,
        )
        .unwrap();
    assert_sheet(&envelope.drawing, &capture("sheet_branch.json"));
}
