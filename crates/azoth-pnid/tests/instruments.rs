//! The instrumented sheet against OpenPnID's captured model and scene.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::layout;
use azoth_pnid::model::{ConnectOptions, PnidDocument, Port};
use azoth_pnid::symbol::Side;
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/sheet_instruments.json");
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

fn rich() -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
    let pipe_in = document
        .place(
            "FlowInPipeOffPageConnector",
            35.0,
            170.0,
            Some("CP-101"),
            0.0,
        )
        .unwrap()
        .id
        .clone();
    let pump = document
        .place("CentrifugalPump", 70.0, 170.0, Some("P-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let valve = document
        .place("GateValve", 120.0, 170.0, Some("XV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let fcv = document
        .place("GlobeValve", 180.0, 170.0, Some("FV-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let tank = document
        .place("StorageTank", 300.0, 170.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let pipe_out = document
        .place(
            "FlowOutPipeOffPageConnector",
            370.0,
            170.0,
            Some("CP-102"),
            0.0,
        )
        .unwrap()
        .id
        .clone();

    let options = |line: &str| ConnectOptions {
        line_number: Some(line.to_string()),
        fluid_code: Some("P".to_string()),
        dn: Some("DN50".to_string()),
        piping_class: Some("A1A".to_string()),
        ..ConnectOptions::default()
    };
    document
        .connect(&pipe_in, "out", &pump, "suction", &options("L-100"))
        .unwrap();
    let first = document
        .connect(&pump, "discharge", &valve, "in", &options("L-101"))
        .unwrap()
        .id
        .clone();
    document
        .connect(&valve, "out", &fcv, "in", &options("L-101"))
        .unwrap();
    document
        .connect(&fcv, "out", &tank, "in", &options("L-101"))
        .unwrap();
    document
        .connect(&tank, "out", &pipe_out, "in", &options("L-102"))
        .unwrap();
    {
        let pipe = document
            .pipes
            .iter_mut()
            .find(|pipe| pipe.id == first)
            .unwrap();
        pipe.insulation = Some("H".to_string());
        pipe.slope = Some("1:100 → T-101".to_string());
    }
    {
        let tank_index = document
            .items
            .iter()
            .position(|item| item.id == tank)
            .unwrap();
        if let Some(port) = document.items[tank_index]
            .ports
            .iter_mut()
            .find(|port| port.name == "manhole")
        {
            port.nozzle_class = Some("AccessNozzle".to_string());
            port.sub_tag = Some("M1".to_string());
        }
        let nozzle_id = document.next_id("Nozzle");
        document.items[tank_index].ports.push(Port {
            name: "n1".to_string(),
            side: Side::East,
            dx: 10.0,
            dy: 10.0,
            nozzle_id,
            chamber_id: None,
            sub_tag: Some("N1".to_string()),
            nozzle_class: Some("InstrumentNozzle".to_string()),
            attrs: Default::default(),
            node_attrs: Default::default(),
        });
    }

    document
        .add_bubble(
            "FT-101",
            "F",
            "T",
            150.0,
            205.0,
            Some(&first),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
    let pipe = document.pipes.iter().find(|pipe| pipe.id == first).unwrap();
    let tap = document.point_on(pipe, 150.0, 170.0);
    document.bubbles[0].tap = Some([tap.0, tap.1]);
    document
        .add_bubble(
            "PT-101",
            "P",
            "T",
            270.0,
            220.0,
            Some(&tank),
            None,
            None,
            None,
            Some("n2"),
            None,
            None,
        )
        .unwrap();
    document
        .add_bubble(
            "LT-101",
            "L",
            "T",
            330.0,
            210.0,
            Some(&tank),
            None,
            None,
            None,
            Some("n1"),
            None,
            None,
        )
        .unwrap();
    document
        .add_bubble(
            "IS-101",
            "I",
            "S",
            220.0,
            245.0,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("interlock"),
        )
        .unwrap();
    let trip = document.add_trip("停泵 P-101", 300.0, 245.0).unwrap();
    let incoming = {
        let item = document
            .place(
                "FlowInSignalOffPageConnector",
                55.0,
                245.0,
                Some("SC-101"),
                0.0,
            )
            .unwrap();
        item.off_page = Some(azoth_pnid::model::OffPageRef {
            number: Some("1".to_string()),
            ref_drawing: Some("PID-102".to_string()),
            ref_connector: Some("2".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.id.clone()
    };
    let outgoing = {
        let item = document
            .place(
                "FlowOutSignalOffPageConnector",
                350.0,
                245.0,
                Some("SC-102"),
                0.0,
            )
            .unwrap();
        item.off_page = Some(azoth_pnid::model::OffPageRef {
            number: Some("2".to_string()),
            ref_drawing: Some("PID-102".to_string()),
            ref_connector: Some("1".to_string()),
            ref_item: None,
            linked_persistent: None,
        });
        item.id.clone()
    };

    document.make_control_valve(&fcv, None).unwrap();
    document.bubbles[0].signal_to = Some(fcv.clone());
    document.add_signal("PT-101", &fcv).unwrap();
    document.add_signal("FT-101", "IS-101").unwrap();
    document.add_signal("IS-101", &trip).unwrap();
    document.add_signal(&incoming, "IS-101").unwrap();
    document.add_signal("IS-101", &outgoing).unwrap();

    let note = document
        .add_note(
            "设备附近严禁明火\n检修时执行盲板抽堵",
            40.0,
            100.0,
            Some("1"),
            3.0,
        )
        .unwrap();
    document
        .update_note(
            &note,
            &azoth_pnid::model::NoteUpdate {
                about: Some(vec![tank, first]),
                ..azoth_pnid::model::NoteUpdate::default()
            },
        )
        .unwrap();
    document
}

#[test]
fn the_instrument_model_is_the_captured_one() {
    let capture = capture();
    let document = rich();

    let bubbles = capture["bubbles"].as_array().expect("bubbles");
    assert_eq!(document.bubbles.len(), bubbles.len());
    for (bubble, expected) in document.bubbles.iter().zip(bubbles) {
        assert_eq!(bubble.id, expected["id"].as_str().unwrap());
        assert_eq!(bubble.tag, expected["tag"].as_str().unwrap());
        assert_eq!(bubble.first, expected["first"].as_str().unwrap());
        assert_eq!(bubble.succ, expected["succ"].as_str().unwrap());
        assert_eq!(bubble.kind, expected["kind"].as_str().unwrap());
        assert_eq!(
            bubble.attached_to.as_deref(),
            expected["attached_to"].as_str()
        );
        assert_eq!(
            bubble.attached_port.as_deref(),
            expected["attached_port"].as_str()
        );
        assert_eq!(bubble.signal_to.as_deref(), expected["signal_to"].as_str());
        assert_eq!(bubble.loop_id.as_deref(), expected["loop"].as_str());
    }

    let signals = capture["signals"].as_array().expect("signals");
    assert_eq!(document.signals.len(), signals.len());
    for (signal, expected) in document.signals.iter().zip(signals) {
        assert_eq!(signal.source, expected["source"].as_str().unwrap());
        assert_eq!(signal.target, expected["target"].as_str().unwrap());
    }

    let trips = capture["trips"].as_array().expect("trips");
    assert_eq!(document.trips.len(), trips.len());
    for (trip, expected) in document.trips.iter().zip(trips) {
        assert_eq!(trip.text, expected["text"].as_str().unwrap());
    }

    let notes = capture["notes"].as_array().expect("notes");
    assert_eq!(document.notes.len(), notes.len());
    for (note, expected) in document.notes.iter().zip(notes) {
        assert_eq!(note.number.as_deref(), expected["number"].as_str());
        assert_eq!(note.size, number(&expected["size"]));
        let expected_about: Vec<String> = expected["about"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert_eq!(note.about, expected_about);
    }

    let actuations = capture["actuations"].as_array().expect("actuations");
    assert_eq!(document.actuations.len(), actuations.len());
    for (actuation, expected) in document.actuations.iter().zip(actuations) {
        assert_eq!(actuation.actuator, expected["actuator"].as_str().unwrap());
        assert_eq!(actuation.valve, expected["valve"].as_str().unwrap());
    }
    let off_page: Vec<&str> = document
        .items
        .iter()
        .filter(|item| item.off_page.is_some())
        .map(|item| item.id.as_str())
        .collect();
    let expected: Vec<&str> = capture["off_page"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["item"].as_str().unwrap())
        .collect();
    assert_eq!(off_page, expected);
}

#[test]
fn the_instrument_scene_is_the_captured_one() {
    let capture = capture();
    let scene = &capture["scene"];
    let document = rich();

    let lines = layout::signal_lines(&document);
    let expected = scene["signal_lines"].as_array().expect("signal lines");
    assert_eq!(lines.len(), expected.len());
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(line.kind, expected["kind"].as_str().unwrap());
        assert_eq!(line.bubble, expected["bubble"].as_str().unwrap());
        assert_eq!(line.other, expected["other"].as_str().unwrap());
        assert_eq!(line.link.as_deref(), expected["link"].as_str());
        let points = expected["points"].as_array().unwrap();
        assert_eq!(line.points.len(), points.len());
        for (ours, expected) in line.points.iter().zip(points) {
            let (x, y) = point(expected);
            assert!(
                close(ours.0, x) && close(ours.1, y),
                "{:?} {ours:?} {x},{y}",
                line.bubble
            );
        }
    }

    let valves = layout::valve_bubbles(&document);
    let expected = scene["valve_bubbles"].as_array().expect("valve bubbles");
    assert_eq!(valves.len(), expected.len());
    for (ours, expected) in valves.iter().zip(expected) {
        assert!(close(ours.0, number(&expected[0])));
        assert!(close(ours.1, number(&expected[1])));
        assert_eq!(ours.2, expected[2].as_str().unwrap());
        assert_eq!(ours.3, expected[3].as_str().unwrap());
        assert_eq!(ours.4, expected[4].as_str().unwrap());
    }

    let function_boxes: std::collections::BTreeMap<String, (f64, f64, f64, f64)> = document
        .bubbles
        .iter()
        .map(|bubble| (bubble.id.clone(), layout::function_box(bubble)))
        .collect();
    let trip_boxes: std::collections::BTreeMap<String, (f64, f64, f64, f64)> = document
        .trips
        .iter()
        .map(|trip| (trip.id.clone(), layout::trip_box(trip)))
        .collect();
    for (name, ours) in [
        ("function_boxes", function_boxes),
        ("trip_boxes", trip_boxes),
    ] {
        let expected = scene[name].as_object().expect("boxes");
        assert_eq!(ours.len(), expected.len());
        for (id, rect) in &ours {
            let expected = expected.get(id).expect("a captured box");
            for (ours, expected) in [
                (rect.0, &expected[0]),
                (rect.1, &expected[1]),
                (rect.2, &expected[2]),
                (rect.3, &expected[3]),
            ] {
                assert!(close(ours, number(expected)), "{name} {id}");
            }
        }
    }

    let expected = scene["voting_boxes"].as_object().expect("votes");
    assert_eq!(document.bubbles.len(), expected.len());
    for bubble in &document.bubbles {
        let ours = layout::voting_box(bubble, Some(&document));
        let expected = &expected[&bubble.id];
        assert_eq!(ours.is_some(), !expected.is_null(), "{}", bubble.id);
    }

    for note in &document.notes {
        let rows = layout::note_rows(note, azoth_pnid::wording::Lang::Zh);
        let expected = scene["note_rows"][&note.id].as_array().expect("rows");
        assert_eq!(rows.len(), expected.len());
        for (ours, expected) in rows.iter().zip(expected) {
            assert_eq!(ours.0, expected[0].as_str().unwrap());
            assert!(close(ours.1, number(&expected[1])));
            assert!(close(ours.2, number(&expected[2])));
        }
    }
}
