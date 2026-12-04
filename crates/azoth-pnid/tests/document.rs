//! The document, its TOML round trip and the projected sheet.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;
use std::path::Path;

use azoth_pnid::model::PnidDocument;
use azoth_pnid::projection::project;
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

fn assert_items(document: &PnidDocument, capture: &Value) {
    let view = project(document);
    let rows = capture["items"].as_array().expect("items");
    assert_eq!(view.items.len(), rows.len());
    for (item, expected) in view.items.iter().zip(rows) {
        assert_eq!(item.id, expected["id"].as_str().unwrap());
        assert_eq!(item.dexpi_class, expected["dexpi_class"].as_str().unwrap());
        assert_eq!(item.kind, expected["kind"].as_str().unwrap());
        assert_eq!(item.tag.as_deref(), expected["tag"].as_str());
        assert!(close(item.x, number(&expected["x"])));
        assert!(close(item.y, number(&expected["y"])));
        assert!(close(item.rotation, number(&expected["rotation"])));
        assert_eq!(item.mirrored, expected["mirrored"].as_bool().unwrap());

        let bbox = expected["bbox"].as_array().expect("bbox");
        assert!(close(item.bbox.min_x, number(&bbox[0])), "{}", item.id);
        assert!(close(item.bbox.min_y, number(&bbox[1])), "{}", item.id);
        assert!(close(item.bbox.max_x, number(&bbox[2])), "{}", item.id);
        assert!(close(item.bbox.max_y, number(&bbox[3])), "{}", item.id);

        let ports = expected["ports"].as_array().expect("ports");
        assert_eq!(item.ports.len(), ports.len(), "{}", item.id);
        for (port, expected) in item.ports.iter().zip(ports) {
            assert_eq!(port.name, expected["name"].as_str().unwrap());
            assert_eq!(
                serde_json::to_value(port.side).unwrap(),
                expected["side"],
                "{}: {} side",
                item.id,
                port.name
            );
            assert!(close(port.x, number(&expected["at"][0])), "{}", item.id);
            assert!(close(port.y, number(&expected["at"][1])), "{}", item.id);
            assert!(close(port.angle, number(&expected["angle"])), "{}", item.id);
            assert_eq!(port.nozzle_id, expected["nozzle_id"].as_str().unwrap());
            assert_eq!(
                port.nozzle_class.as_deref(),
                expected["nozzle_class"].as_str()
            );
            assert_eq!(port.sub_tag.as_deref(), expected["sub_tag"].as_str());
        }
    }
}

fn place_three() -> PnidDocument {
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
    document
}

#[test]
fn the_placed_sheet_is_the_captured_one() {
    let document = place_three();
    assert_items(&document, &capture("sheet_place.json"));
}

#[test]
fn mirror_then_rotate_is_the_captured_transform() {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 90.0)
        .unwrap();
    document
        .place("Tank", 240.0, 150.0, Some("T-101"), 0.0)
        .unwrap();
    document.items.last_mut().unwrap().mirrored = true;
    document
        .place("GlobeValve", 160.0, 200.0, Some("FV-101"), 180.0)
        .unwrap();
    document.items.last_mut().unwrap().mirrored = true;
    assert_items(&document, &capture("sheet_rotate_mirror.json"));
}

#[test]
fn the_native_toml_round_trips_and_rebuilds_the_sequence() {
    let document = place_three();
    let text = document.to_toml().expect("writes");
    let mut back = PnidDocument::open(&text).expect("reads");
    assert_eq!(back.items.len(), 3);
    assert_eq!(back.to_toml().expect("writes"), text);
    let placed = back
        .place("BallValve", 300.0, 100.0, Some("XV-102"), 0.0)
        .unwrap();
    assert_eq!(placed.id.as_str(), "BallValve-2");
}

#[test]
fn a_small_fitting_has_an_eight_millimetre_click_target() {
    let document = place_three();
    let view = project(&document);
    let valve = view
        .items
        .iter()
        .find(|item| item.dexpi_class == "BallValve")
        .expect("the valve");
    assert!(close(valve.bbox.max_y - valve.bbox.min_y, 5.0));
    assert!(close(valve.hit.max_y - valve.hit.min_y, 8.0));
}

#[test]
fn the_title_block_keeps_the_drawing_number_in_step() {
    let mut document = PnidDocument::blank();
    let mut fields = BTreeMap::new();
    fields.insert("drawing_no".to_string(), "PID-201".to_string());
    fields.insert("title".to_string(), "Test sheet".to_string());
    document.set_title_block(&fields).expect("sets");
    assert_eq!(document.id, "PID-201");
    assert_eq!(document.title_block.title, "Test sheet");
    fields.insert("drawing_no".to_string(), String::new());
    assert!(document.set_title_block(&fields).is_err());
}

#[test]
fn a_schema_this_crate_does_not_write_is_refused() {
    let text = "schema_version = 2\nid = \"PID-001\"\nwidth = 420.0\nheight = 297.0\n";
    assert!(PnidDocument::open(text).is_err());
}
