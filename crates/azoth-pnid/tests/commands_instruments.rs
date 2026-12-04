//! The instrument edit commands against OpenPnID's captured outcomes.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::command::Command;
use azoth_pnid::editor::Editor;
use azoth_pnid::model::{BubbleUpdate, NoteUpdate, PnidDocument};
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/commands_instruments.json");
    serde_json::from_str(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")),
    )
    .expect("a capture is JSON")
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn place_base() -> PnidDocument {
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

fn rich() -> PnidDocument {
    // The sheet the capture is built on: one pump, one control valve, one tank,
    // one measuring balloon and one interlock.
    let mut document = PnidDocument::blank();
    document.id = "PID-101".to_string();
    document.title_block.drawing_no = "PID-101".to_string();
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
        .place("Tank", 300.0, 170.0, Some("T-101"), 0.0)
        .unwrap()
        .id
        .clone();
    let first = document
        .connect(
            &pump,
            "discharge",
            &valve,
            "in",
            &azoth_pnid::model::ConnectOptions {
                line_number: Some("L-101".to_string()),
                fluid_code: Some("P".to_string()),
                ..Default::default()
            },
        )
        .unwrap()
        .id
        .clone();
    document
        .connect(
            &valve,
            "out",
            &fcv,
            "in",
            &azoth_pnid::model::ConnectOptions {
                line_number: Some("L-101".to_string()),
                fluid_code: Some("P".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    document
        .connect(
            &fcv,
            "out",
            &tank,
            "in",
            &azoth_pnid::model::ConnectOptions {
                line_number: Some("L-101".to_string()),
                fluid_code: Some("P".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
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
            None,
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
            None,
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
    document.add_trip("停泵 P-101", 300.0, 245.0).unwrap();
    let incoming = document
        .place(
            "FlowInSignalOffPageConnector",
            55.0,
            245.0,
            Some("SC-101"),
            0.0,
        )
        .unwrap()
        .id
        .clone();
    let outgoing = document
        .place(
            "FlowOutSignalOffPageConnector",
            350.0,
            245.0,
            Some("SC-102"),
            0.0,
        )
        .unwrap()
        .id
        .clone();
    document.make_control_valve(&fcv, None).unwrap();
    document.bubbles[0].signal_to = Some(fcv);
    document.add_signal("PT-101", "GlobeValve-1").unwrap();
    document.add_signal("FT-101", "IS-101").unwrap();
    document.add_signal("IS-101", "Trip-1").unwrap();
    document.add_signal(&incoming, "IS-101").unwrap();
    document.add_signal("IS-101", &outgoing).unwrap();
    document
        .add_note(
            "设备附近严禁明火\n检修时执行盲板抽堵",
            40.0,
            100.0,
            Some("1"),
            3.0,
        )
        .unwrap();
    document
}

#[test]
fn the_instrument_commands_have_the_captured_outcomes() {
    let capture = capture();
    let cases = capture["commands"].as_array().expect("commands");

    for case in cases {
        let name = case["name"].as_str().expect("a name");
        let outcome = &case["outcome"];
        match name {
            "add_bubble" => {
                let mut document = place_base();
                let pump = document.items[0].id.clone();
                let id = document
                    .add_bubble(
                        "FT-201",
                        "F",
                        "T",
                        210.0,
                        180.0,
                        Some(&pump),
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                    )
                    .unwrap();
                assert_eq!(id, outcome["bubble"].as_str().unwrap());
                assert_eq!(
                    document.bubble(&id).unwrap().tag,
                    outcome["tag"].as_str().unwrap()
                );
                assert_eq!(
                    document.bubble(&id).unwrap().loop_id.as_deref(),
                    outcome["loop"].as_str()
                );
            }
            "update_bubble" => {
                let mut document = rich();
                document
                    .update_bubble(
                        "FT-101",
                        &BubbleUpdate {
                            voting: Some("2oo3".to_string()),
                            sil: Some("SIL2".to_string()),
                            location: Some("CentralLocation".to_string()),
                            loop_id: Some("201".to_string()),
                            tag: Some("FIT-201".to_string()),
                            ..BubbleUpdate::default()
                        },
                    )
                    .unwrap();
                let bubble = document.bubble("FT-101").unwrap();
                assert_eq!(bubble.tag, outcome["tag"].as_str().unwrap());
                assert_eq!(bubble.voting.as_deref(), outcome["voting"].as_str());
                assert_eq!(bubble.sil.as_deref(), outcome["sil"].as_str());
                assert_eq!(bubble.location, outcome["location"].as_str().unwrap());
                assert_eq!(bubble.loop_id.as_deref(), outcome["loop"].as_str());
            }
            "add_signal" => {
                let mut document = rich();
                let signal = document.add_signal("FT-101", "Trip-1").unwrap();
                assert_eq!(signal.as_deref(), outcome["signal"].as_str());
            }
            "add_trip" => {
                let mut document = rich();
                let id = document.add_trip("停泵 P-102", 250.0, 260.0).unwrap();
                assert_eq!(id, outcome["trip"].as_str().unwrap());
                assert_eq!(
                    document.trips.last().unwrap().text,
                    outcome["text"].as_str().unwrap()
                );
            }
            "update_trip" => {
                let mut document = rich();
                document
                    .update_trip("Trip-1", Some("停泵 P-103"), Some(280.0), Some(270.0))
                    .unwrap();
                let trip = &document.trips[0];
                assert_eq!(trip.text, outcome["text"].as_str().unwrap());
                assert!((trip.x - number(&outcome["x"])).abs() < 1e-9);
                assert!((trip.y - number(&outcome["y"])).abs() < 1e-9);
            }
            "add_note" => {
                let mut document = rich();
                let id = document
                    .add_note("排污至地漏", 60.0, 70.0, Some("2"), 3.5)
                    .unwrap();
                assert_eq!(id, outcome["note"].as_str().unwrap());
                let note = document.note(&id).unwrap();
                assert_eq!(note.text, outcome["text"].as_str().unwrap());
                assert_eq!(note.number.as_deref(), outcome["number"].as_str());
                assert!((note.size - number(&outcome["size"])).abs() < 1e-9);
            }
            "update_note" => {
                let mut document = rich();
                document
                    .update_note(
                        "Note-1",
                        &NoteUpdate {
                            text: Some(
                                "设备附近严禁明火\n检修时执行盲板抽堵\n并办理作业票".to_string(),
                            ),
                            number: Some("3".to_string()),
                            size: Some(3.5),
                            x: Some(45.0),
                            y: Some(105.0),
                            about: Some(vec!["GateValve-1".to_string()]),
                        },
                    )
                    .unwrap();
                let note = document.note("Note-1").unwrap();
                assert_eq!(note.number.as_deref(), outcome["number"].as_str());
                assert!((note.size - number(&outcome["size"])).abs() < 1e-9);
                assert_eq!(note.about[0], outcome["about"][0].as_str().unwrap());
            }
            "actuate" => {
                let mut document = place_base();
                let valve = document
                    .place("GlobeValve", 180.0, 180.0, Some("FV-201"), 0.0)
                    .unwrap()
                    .id
                    .clone();
                let actuator = document.make_control_valve(&valve, None).unwrap();
                assert_eq!(actuator, outcome["actuator"].as_str().unwrap());
                assert_eq!(document.actuations[0].valve, valve);
            }
            "add_nozzle_at" => {
                let document = place_base();
                let mut editor = Editor::open(&document.to_toml().unwrap()).unwrap();
                let envelope = editor
                    .apply(&Command::AddNozzleAt {
                        item: "CentrifugalPump-1".to_string(),
                        x: 100.0,
                        y: 160.0,
                        nozzle_class: Some("InstrumentNozzle".to_string()),
                    })
                    .unwrap();
                assert_eq!(envelope.outcome.unwrap().ports[0], "n1");
                let port = editor
                    .document()
                    .get("CentrifugalPump-1")
                    .unwrap()
                    .port("n1")
                    .unwrap();
                assert_eq!(port.side, azoth_pnid::symbol::Side::North);
                assert!((port.dx - number(&outcome["dx"])).abs() < 1e-9);
                assert!((port.dy - number(&outcome["dy"])).abs() < 1e-9);
            }
            "batch_bubble" => {
                let document = rich();
                let mut editor = Editor::open(&document.to_toml().unwrap()).unwrap();
                editor
                    .apply(&Command::Batch {
                        changes: vec![azoth_pnid::command::BatchChange {
                            kind: "bubble".to_string(),
                            id: "FT-101".to_string(),
                            set: [
                                ("tag".to_string(), "FIT-202".to_string()),
                                ("loop".to_string(), "202".to_string()),
                            ]
                            .into_iter()
                            .collect(),
                        }],
                    })
                    .unwrap();
                let bubble = editor.document().bubble("FT-101").unwrap();
                assert_eq!(bubble.tag, outcome["tag"].as_str().unwrap());
                assert_eq!(bubble.loop_id.as_deref(), outcome["loop"].as_str());
            }
            other => panic!("unhandled captured command {other}"),
        }
    }
}
