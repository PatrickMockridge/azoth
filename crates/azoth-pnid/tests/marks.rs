//! Jumps, labels and pipe marks against OpenPnID's captured scene.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::layout;
use azoth_pnid::marks;
use azoth_pnid::model::{ConnectOptions, PnidDocument};
use azoth_pnid::projection::{PlacedPrimitive, TextAnchor};
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/sheet_marks.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("a capture is JSON")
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

fn anchor(value: &Value) -> TextAnchor {
    match value.as_str() {
        Some("start") => TextAnchor::Start,
        Some("end") => TextAnchor::End,
        _ => TextAnchor::Middle,
    }
}

fn document() -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    let left = document
        .place("CentrifugalPump", 60.0, 120.0, Some("P-201"), 0.0)
        .unwrap()
        .id
        .clone();
    let right = document
        .place("Tank", 300.0, 120.0, Some("T-201"), 0.0)
        .unwrap()
        .id
        .clone();
    let low = document
        .place("CentrifugalPump", 180.0, 40.0, Some("P-202"), 0.0)
        .unwrap()
        .id
        .clone();
    let high = document
        .place("Tank", 180.0, 250.0, Some("T-202"), 0.0)
        .unwrap()
        .id
        .clone();
    let horizontal = document
        .connect(
            &left,
            "discharge",
            &right,
            "in",
            &ConnectOptions {
                line_number: Some("L-201".to_string()),
                fluid_code: Some("P".to_string()),
                dn: Some("DN80".to_string()),
                piping_class: Some("A1A".to_string()),
                ..ConnectOptions::default()
            },
        )
        .unwrap()
        .id
        .clone();
    let vertical = document
        .connect(
            &low,
            "discharge",
            &high,
            "in",
            &ConnectOptions {
                line_number: Some("L-202".to_string()),
                fluid_code: Some("CW".to_string()),
                dn: Some("DN50".to_string()),
                piping_class: Some("A1A".to_string()),
                ..ConnectOptions::default()
            },
        )
        .unwrap()
        .id
        .clone();
    document
        .pipes
        .iter_mut()
        .find(|pipe| pipe.id == horizontal)
        .unwrap()
        .route_points = Some(vec![[75.0, 120.0], [285.0, 120.0]]);
    document
        .pipes
        .iter_mut()
        .find(|pipe| pipe.id == vertical)
        .unwrap()
        .route_points = Some(vec![[180.0, 55.0], [180.0, 235.0]]);
    document
        .pipes
        .iter_mut()
        .find(|pipe| pipe.id == horizontal)
        .unwrap()
        .insulation = Some("H".to_string());
    document
        .pipes
        .iter_mut()
        .find(|pipe| pipe.id == horizontal)
        .unwrap()
        .slope = Some("1:100 → T-201".to_string());
    document
}

#[test]
fn the_marks_scene_is_the_captured_one() {
    let capture = capture();
    let scene = &capture["scene"];
    let document = document();

    let jumps = layout::jump_points(&document);
    let expected_jumps = scene["jumps"].as_object().expect("jumps");
    assert_eq!(jumps.len(), expected_jumps.len());
    for (pipe, expected) in expected_jumps {
        let ours = jumps.get(pipe).expect("a captured pipe");
        let expected = expected.as_array().expect("jump points");
        assert_eq!(ours.len(), expected.len(), "{pipe}");
        for (ours, expected) in ours.iter().zip(expected) {
            let (x, y) = point(expected);
            assert!(close(ours.0, x) && close(ours.1, y), "{pipe}");
        }
    }
    assert!(layout::unbridged_crossings(&document).is_empty());
    assert_eq!(scene["valve_bubbles"].as_array().unwrap().len(), 0);
    assert_eq!(scene["signal_lines"].as_array().unwrap().len(), 0);

    let spots = layout::label_spots(&document);
    let lettered = layout::lettered_pipes(&document);
    for (name, ours_map) in [("label_spots", &spots), ("lettered", &lettered)] {
        let expected = scene[name].as_object().expect("a spot map");
        assert_eq!(ours_map.len(), expected.len(), "{name}");
        for (owner, spot) in expected {
            let ours = ours_map.get(owner).expect("a captured label");
            assert!(
                close(ours.x, number(&spot["x"])),
                "{name} {owner} x: ours {} expected {}",
                ours.x,
                number(&spot["x"])
            );
            assert!(
                close(ours.y, number(&spot["y"])),
                "{name} {owner} y: ours {} expected {}",
                ours.y,
                number(&spot["y"])
            );
            assert_eq!(ours.anchor, anchor(&spot["anchor"]), "{name} {owner}");
        }
    }

    let pipe_marks = marks::pipe_marks(&document, &lettered);
    let expected_marks = scene["pipe_marks"].as_object().expect("marks");
    assert_eq!(pipe_marks.len(), expected_marks.len());
    for (pipe, expected) in expected_marks {
        let ours = pipe_marks.get(pipe).expect("a captured pipe");
        let expected = expected.as_array().expect("marks");
        assert_eq!(ours.len(), expected.len(), "{pipe}");
        for (ours, expected) in ours.iter().zip(expected) {
            assert_eq!(ours.kind, expected["kind"].as_str().unwrap());
            assert_eq!(ours.symbol, expected["symbol"].as_str().unwrap());
            assert!(close(ours.x, number(&expected["x"])));
            assert!(close(ours.y, number(&expected["y"])));
            assert!(close(ours.angle, number(&expected["angle"])));
            assert_eq!(ours.primary, expected["primary"].as_bool().unwrap());
        }
    }

    let routes = document.routes();
    let expected_primitives = scene["pipe_primitives"].as_object().expect("primitives");
    for (pipe, expected) in expected_primitives {
        let points: Vec<(f64, f64)> = routes[pipe]
            .iter()
            .map(|point| (point.0, point.1))
            .collect();
        let ours = layout::pipe_primitives(&points, &jumps[pipe]);
        let expected = expected.as_array().expect("primitives");
        assert_eq!(ours.len(), expected.len(), "{pipe}");
        for (ours, expected) in ours.iter().zip(expected) {
            match (ours, expected["type"].as_str().unwrap()) {
                (PlacedPrimitive::Polyline { points, .. }, "polyline") => {
                    let expected = expected["points"].as_array().expect("points");
                    assert_eq!(points.len(), expected.len());
                    for (ours, expected) in points.iter().zip(expected) {
                        let (x, y) = point(expected);
                        assert!(close(ours.x, x) && close(ours.y, y));
                    }
                }
                (
                    PlacedPrimitive::Arc {
                        center,
                        radius,
                        start,
                        end,
                        ..
                    },
                    "arc",
                ) => {
                    let (x, y) = point(&expected["center"]);
                    assert!(close(center.x, x) && close(center.y, y));
                    assert!(close(*radius, number(&expected["radius"])));
                    assert!(close(*start, number(&expected["start"])));
                    assert!(close(*end, number(&expected["end"])));
                }
                (ours, kind) => panic!("{pipe}: unexpected {ours:?} for {kind}"),
            }
        }
    }
}
