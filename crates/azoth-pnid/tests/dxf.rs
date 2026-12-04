//! The native DXF entities against OpenPnID's ezdxf capture.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::path::Path;

use azoth_pnid::dxf;
use azoth_pnid::projection::project;
use serde_json::Value;

mod support;

fn normalise(value: &mut Value) {
    match value {
        Value::Number(number) => {
            if let Some(float) = number.as_f64() {
                let rounded = (float * 1e6).round() / 1e6;
                *value = Value::from(if rounded == 0.0 { 0.0 } else { rounded });
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(normalise),
        Value::Object(map) => map.values_mut().for_each(normalise),
        _ => {}
    }
}

fn signature(entity: &Value) -> String {
    let mut entity = entity.clone();
    if let Some(object) = entity.as_object_mut() {
        object.remove("xdata");
        object.remove("lineweight");
    }
    normalise(&mut entity);
    serde_json::to_string(&entity).expect("a signature")
}

#[test]
fn the_dxf_entities_are_the_captured_ones() {
    let view = project(&support::rich());
    let drawing = dxf::records(&view);
    let ours: Vec<String> = drawing
        .entities
        .iter()
        .map(|entity| signature(&serde_json::to_value(entity).unwrap()))
        .collect();
    let mut ours = ours;
    ours.sort();

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/dxf_signatures.json");
    let capture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut theirs: Vec<String> = capture["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(signature)
        .collect();
    theirs.sort();
    if ours != theirs {
        let missing: Vec<&String> = theirs.iter().filter(|row| !ours.contains(row)).collect();
        let extra: Vec<&String> = ours.iter().filter(|row| !theirs.contains(row)).collect();
        panic!(
            "missing {} entities:\n{}\nextra {} entities:\n{}",
            missing.len(),
            missing
                .iter()
                .take(8)
                .map(|row| row.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            extra.len(),
            extra
                .iter()
                .take(8)
                .map(|row| row.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
}

#[test]
fn the_dxf_bytes_are_deterministic() {
    let view = project(&support::rich());
    let first = dxf::write(&dxf::records(&view));
    let second = dxf::write(&dxf::records(&view));
    assert_eq!(first, second);
    assert!(first.starts_with("0\nSECTION\n"));
    assert!(first.contains("AC1015"));
    assert!(first.ends_with("0\nEOF\n"));
}
