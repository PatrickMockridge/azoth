//! The Proteus round trip against OpenPnID's captured import.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;
use std::path::Path;

use azoth_pnid::proteus_import::import;
use serde_json::Value;

fn capture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/proteus/import.json");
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

#[test]
fn the_imported_document_is_the_captured_one() {
    let xml = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../validation/openpnid/captures/proteus/sheet_instruments.xml"),
    )
    .expect("the Proteus capture");
    let (document, report) = import(&xml).expect("imports");
    let capture = capture();
    let expected = &capture["drawing"];

    let by_id: BTreeMap<&str, &Value> = expected["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_str().unwrap(), item))
        .collect();
    assert_eq!(document.items.len(), by_id.len());
    for item in &document.items {
        let wanted = by_id
            .get(item.id.as_str())
            .unwrap_or_else(|| panic!("unexpected item {}", item.id));
        assert_eq!(item.dexpi_class, wanted["dexpi_class"].as_str().unwrap());
        assert_eq!(item.kind.section(), wanted["kind"].as_str().unwrap());
        assert_eq!(item.tag.as_deref(), wanted["tag"].as_str());
        assert!(close(item.x, number(&wanted["x"])), "{} x", item.id);
        assert!(close(item.y, number(&wanted["y"])), "{} y", item.id);
        let ports = wanted["ports"].as_array().unwrap();
        assert_eq!(item.ports.len(), ports.len(), "{}", item.id);
        for (port, wanted) in item.ports.iter().zip(ports) {
            assert_eq!(port.name, wanted["name"].as_str().unwrap());
            assert_eq!(serde_json::to_value(port.side).unwrap(), wanted["side"]);
            assert!(
                close(port.dx, number(&wanted["dx"])),
                "{} {}",
                item.id,
                port.name
            );
            assert!(
                close(port.dy, number(&wanted["dy"])),
                "{} {}",
                item.id,
                port.name
            );
            assert_eq!(
                port.nozzle_class.as_deref(),
                wanted["nozzle_class"].as_str()
            );
            assert_eq!(port.sub_tag.as_deref(), wanted["sub_tag"].as_str());
        }
        let wanted_attrs: BTreeMap<String, String> = wanted["attrs"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
            .collect();
        assert_eq!(item.attrs, wanted_attrs, "{}", item.id);
    }

    let wanted_pipes = expected["pipes"].as_array().unwrap();
    assert_eq!(document.pipes.len(), wanted_pipes.len());
    for (pipe, wanted) in document.pipes.iter().zip(wanted_pipes) {
        assert_eq!(pipe.id, wanted["id"].as_str().unwrap());
        assert_eq!(pipe.from_item, wanted["from_item"].as_str().unwrap());
        assert_eq!(pipe.from_port, wanted["from_port"].as_str().unwrap());
        assert_eq!(pipe.to_item, wanted["to_item"].as_str().unwrap());
        assert_eq!(pipe.to_port, wanted["to_port"].as_str().unwrap());
        assert_eq!(pipe.line_number.as_deref(), wanted["line_number"].as_str());
        assert_eq!(pipe.fluid_code.as_deref(), wanted["fluid_code"].as_str());
        assert_eq!(pipe.dn.as_deref(), wanted["dn"].as_str());
        assert_eq!(
            pipe.piping_class.as_deref(),
            wanted["piping_class"].as_str()
        );
        assert_eq!(pipe.insulation.as_deref(), wanted["insulation"].as_str());
        assert_eq!(pipe.slope.as_deref(), wanted["slope"].as_str());
        let route = wanted["route"].as_array().unwrap();
        let ours = pipe.route_points.as_ref().unwrap();
        assert_eq!(ours.len(), route.len());
        for (point, wanted) in ours.iter().zip(route) {
            assert!(close(point[0], number(&wanted[0])));
            assert!(close(point[1], number(&wanted[1])));
        }
    }

    let wanted_bubbles = expected["bubbles"].as_array().unwrap();
    assert_eq!(document.bubbles.len(), wanted_bubbles.len());
    for (bubble, wanted) in document.bubbles.iter().zip(wanted_bubbles) {
        assert_eq!(bubble.id, wanted["id"].as_str().unwrap());
        assert_eq!(bubble.first, wanted["first"].as_str().unwrap());
        assert_eq!(bubble.succ, wanted["succ"].as_str().unwrap());
        assert_eq!(bubble.kind, wanted["kind"].as_str().unwrap());
        assert_eq!(bubble.location, wanted["location"].as_str().unwrap());
        assert_eq!(
            bubble.attached_to.as_deref(),
            wanted["attached_to"].as_str()
        );
        assert_eq!(
            bubble.attached_port.as_deref(),
            wanted["attached_port"].as_str()
        );
        assert_eq!(bubble.signal_to.as_deref(), wanted["signal_to"].as_str());
        assert_eq!(bubble.loop_id.as_deref(), wanted["loop"].as_str());
        assert_eq!(bubble.sensor_tag.as_deref(), wanted["sensor_tag"].as_str());
        assert_eq!(
            bubble.actuator_tag.as_deref(),
            wanted["actuator_tag"].as_str()
        );
    }

    let wanted_signals = expected["signals"].as_array().unwrap();
    assert_eq!(document.signals.len(), wanted_signals.len());
    for (signal, wanted) in document.signals.iter().zip(wanted_signals) {
        assert_eq!(signal.id, wanted["id"].as_str().unwrap());
        assert_eq!(signal.source, wanted["source"].as_str().unwrap());
        assert_eq!(signal.target, wanted["target"].as_str().unwrap());
    }

    assert_eq!(document.trips.len(), 1);
    assert_eq!(
        document.trips[0].text,
        expected["trips"][0]["text"].as_str().unwrap()
    );
    assert_eq!(document.actuations.len(), 1);
    assert_eq!(
        document.actuations[0].actuator,
        expected["actuations"][0]["actuator"].as_str().unwrap()
    );
    assert_eq!(document.notes.len(), 1);
    assert_eq!(
        document.notes[0].id,
        expected["notes"][0]["id"].as_str().unwrap()
    );
    assert_eq!(
        document.notes[0].text,
        expected["notes"][0]["text"].as_str().unwrap()
    );
    assert_eq!(
        document.notes[0].about,
        expected["notes"][0]["about"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    );

    let expected_off: Vec<(String, Option<String>, Option<String>, Option<String>)> =
        expected["off_page"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    entry["item"].as_str().unwrap().to_string(),
                    entry["number"].as_str().map(str::to_string),
                    entry["ref_drawing"].as_str().map(str::to_string),
                    entry["ref_connector"].as_str().map(str::to_string),
                )
            })
            .collect();
    let ours: Vec<(String, Option<String>, Option<String>, Option<String>)> = document
        .items
        .iter()
        .filter_map(|item| {
            item.off_page.as_ref().map(|reference| {
                (
                    item.id.clone(),
                    reference.number.clone(),
                    reference.ref_drawing.clone(),
                    reference.ref_connector.clone(),
                )
            })
        })
        .collect();
    assert_eq!(ours, expected_off);

    assert_eq!(report.items, 9);
    assert_eq!(report.pipes, 5);
    assert_eq!(report.connections, 5);
    assert_eq!(report.nozzles, 10);
    assert_eq!(report.bubbles, 4);
    assert_eq!(report.notes, 1);
}
