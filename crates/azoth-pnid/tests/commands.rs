//! Each edit command, against the OpenPnID capture of the same command.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::editor::{Editor, Envelope};
use azoth_pnid::model::PnidDocument;
use azoth_pnid::projection::DrawingView;
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/commands.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("the capture is JSON")
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-6
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn editor_at(items: &[(&str, f64, f64, &str)]) -> Editor {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    for (class, x, y, tag) in items {
        document.place(class, *x, *y, Some(tag), 0.0).unwrap();
    }
    Editor::open(&document.to_toml().expect("writes")).expect("reads")
}

fn base() -> Editor {
    editor_at(&[
        ("CentrifugalPump", 100.0, 150.0, "P-101"),
        ("BallValve", 160.0, 150.0, "XV-101"),
        ("Tank", 240.0, 150.0, "T-101"),
    ])
}

fn after(editor: &mut Editor, command: &str) -> Envelope {
    editor
        .apply_json(command)
        .unwrap_or_else(|error| panic!("{command}: {error}"))
}

fn assert_view(view: &DrawingView, expected: &Value) {
    let rows = expected["items"].as_array().expect("items");
    assert_eq!(view.items.len(), rows.len());
    for (item, row) in view.items.iter().zip(rows) {
        assert_eq!(item.id, row["id"].as_str().unwrap());
        assert_eq!(item.dexpi_class, row["dexpi_class"].as_str().unwrap());
        assert_eq!(item.kind, row["kind"].as_str().unwrap());
        assert_eq!(item.tag.as_deref(), row["tag"].as_str());
        assert!(close(item.x, number(&row["x"])), "{}", item.id);
        assert!(close(item.y, number(&row["y"])), "{}", item.id);
        assert!(
            close(item.rotation, number(&row["rotation"])),
            "{}",
            item.id
        );
        assert_eq!(item.mirrored, row["mirrored"].as_bool().unwrap());
        let bbox = row["bbox"].as_array().expect("bbox");
        assert!(close(item.bbox.min_x, number(&bbox[0])), "{}", item.id);
        assert!(close(item.bbox.min_y, number(&bbox[1])), "{}", item.id);
        assert!(close(item.bbox.max_x, number(&bbox[2])), "{}", item.id);
        assert!(close(item.bbox.max_y, number(&bbox[3])), "{}", item.id);
        let ports = row["ports"].as_array().expect("ports");
        assert_eq!(item.ports.len(), ports.len(), "{}", item.id);
        for (port, expected) in item.ports.iter().zip(ports) {
            assert_eq!(port.name, expected["name"].as_str().unwrap());
            assert_eq!(port.nozzle_id, expected["nozzle_id"].as_str().unwrap());
            assert!(close(port.x, number(&expected["at"][0])), "{}", item.id);
            assert!(close(port.y, number(&expected["at"][1])), "{}", item.id);
            assert!(close(port.angle, number(&expected["angle"])), "{}", item.id);
        }
    }
}

fn expected(capture: &Value, name: &str) -> Value {
    capture["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("no capture for {name}"))
        .clone()
}

#[test]
fn the_base_sheet_commands_match_the_capture() {
    let capture = capture();
    let cases = [
        (
            "place",
            r#"{"command":"place","dexpi_class":"BallValve","x":300.0,"y":100.0}"#,
        ),
        (
            "move",
            r#"{"command":"move","item":"CentrifugalPump-1","x":110.0,"y":160.0}"#,
        ),
        (
            "rotate",
            r#"{"command":"rotate","item":"CentrifugalPump-1","by":90.0}"#,
        ),
        (
            "mirror",
            r#"{"command":"mirror","item":"CentrifugalPump-1"}"#,
        ),
        ("delete", r#"{"command":"delete","id":"BallValve-1"}"#),
        (
            "duplicate",
            r#"{"command":"duplicate","ids":["CentrifugalPump-1"]}"#,
        ),
        (
            "update_item",
            r#"{"command":"update_item","item":"CentrifugalPump-1","tag":"P-201"}"#,
        ),
        (
            "batch",
            r#"{"command":"batch","changes":[{"kind":"item","id":"CentrifugalPump-1","set":{"tag":"P-101","Service":"crude"}},{"kind":"item","id":"BallValve-1","set":{"tag":"XV-101","Service":"crude"}}]}"#,
        ),
        (
            "move_many",
            r#"{"command":"move_many","ids":["CentrifugalPump-1","BallValve-1"],"dx":10.0,"dy":-5.0}"#,
        ),
        (
            "delete_many",
            r#"{"command":"delete_many","ids":["CentrifugalPump-1","BallValve-1"]}"#,
        ),
        (
            "add_nozzle",
            r#"{"command":"add_nozzle","item":"CentrifugalPump-1","name":"n1","side":"north","dx":0.0,"dy":10.0}"#,
        ),
        (
            "set_title_block",
            r#"{"command":"set_title_block","fields":{"drawing_no":"PID-201","title":"Test sheet","revision":"A"}}"#,
        ),
    ];
    for (name, command) in cases {
        let mut editor = base();
        let envelope = after(&mut editor, command);
        assert_view(&envelope.drawing, &expected(&capture, name)["after"]);
    }
}

#[test]
fn remove_nozzle_removes_the_added_one() {
    let capture = capture();
    let mut editor = base();
    after(
        &mut editor,
        r#"{"command":"add_nozzle","item":"CentrifugalPump-1","name":"n1","side":"north","dx":0.0,"dy":10.0}"#,
    );
    let envelope = after(
        &mut editor,
        r#"{"command":"remove_nozzle","item":"CentrifugalPump-1","name":"n1"}"#,
    );
    assert_view(
        &envelope.drawing,
        &expected(&capture, "remove_nozzle")["after"],
    );
}

#[test]
fn pull_in_brings_an_off_sheet_item_back() {
    let capture = capture();
    let mut editor = editor_at(&[
        ("CentrifugalPump", -50.0, -50.0, "P-101"),
        ("BallValve", 160.0, 150.0, "XV-101"),
        ("Tank", 240.0, 150.0, "T-101"),
    ]);
    let envelope = after(&mut editor, r#"{"command":"pull_in"}"#);
    assert_view(&envelope.drawing, &expected(&capture, "pull_in")["after"]);
}

#[test]
fn a_duplicate_tag_is_refused_and_leaves_the_document_alone() {
    let mut editor = base();
    let error = editor
        .apply_json(
            r#"{"command":"place","dexpi_class":"BallValve","x":300.0,"y":100.0,"tag":"P-101"}"#,
        )
        .expect_err("a duplicate tag");
    assert!(matches!(error, azoth_pnid::PnidError::DuplicateTag { .. }));
    assert_eq!(editor.document().items.len(), 3);
}

#[test]
fn undo_and_redo_return_the_document_and_the_sheet() {
    let mut editor = base();
    let before = editor.document().clone();
    after(
        &mut editor,
        r#"{"command":"move","item":"CentrifugalPump-1","x":110.0,"y":160.0}"#,
    );
    assert_eq!(editor.document().items[0].x, 110.0);
    editor.undo().expect("undo");
    assert_eq!(editor.document(), &before);
    editor.redo().expect("redo");
    assert_eq!(editor.document().items[0].x, 110.0);
}
