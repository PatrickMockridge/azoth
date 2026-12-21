//! The P&ID as DEXPI XML: structural inventory against OpenPnID and the XSD.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use azoth_dexpi::model::{Child, ComponentChild, Document, Object};
use azoth_pnid::dexpi::export;
use azoth_pnid::model::{ConnectOptions, PnidDocument};

mod support;

fn connected() -> PnidDocument {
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
    let options = ConnectOptions {
        line_number: Some("L-101".to_string()),
        fluid_code: Some("P".to_string()),
        dn: Some("DN50".to_string()),
        piping_class: Some("A1A".to_string()),
        follow_flow: true,
        ..ConnectOptions::default()
    };
    document
        .connect(
            "CentrifugalPump-1",
            "discharge",
            "BallValve-1",
            "in",
            &options,
        )
        .unwrap();
    document
        .connect("BallValve-1", "out", "Tank-1", "in", &options)
        .unwrap();
    document
}

fn signatures(document: &Document) -> BTreeMap<String, usize> {
    fn walk(object: &Object, out: &mut BTreeMap<String, usize>) {
        if object.ty == "Core/PersistentIdentifier" {
            return;
        }
        let mut properties: Vec<&str> = object
            .children
            .iter()
            .filter_map(|child| match child {
                Child::Data(data) => Some(data.property.as_str()),
                _ => None,
            })
            .collect();
        properties.sort_unstable();
        *out.entry(format!("{}|{}", object.ty, properties.join(",")))
            .or_default() += 1;
        for child in &object.children {
            match child {
                Child::Object(object) => walk(object, out),
                Child::Components(components) => {
                    for entry in &components.children {
                        if let ComponentChild::Object(object) = entry {
                            walk(object, out);
                        }
                    }
                }
                Child::Data(_) | Child::References(_) => {}
            }
        }
    }
    let mut out = BTreeMap::new();
    for child in &document.model.children {
        if let Child::Object(object) = child {
            walk(object, &mut out);
        }
    }
    out
}

#[test]
fn the_export_has_the_captured_object_inventory() {
    let document = connected();
    let report = export(&document).expect("exports");
    let ours = azoth_dexpi::reader::read(&report.xml).expect("reads its own export");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/dexpi/sheet_connect.xml");
    let capture = std::fs::read_to_string(&path).expect("the capture");
    let theirs = azoth_dexpi::reader::read(&capture).expect("reads the capture");
    assert_eq!(signatures(&ours.document), signatures(&theirs.document));
}

#[test]
fn the_rich_export_has_the_captured_instrument_inventory() {
    let report = export(&support::rich()).expect("exports");
    let ours = azoth_dexpi::reader::read(&report.xml).expect("reads its own export");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/openpnid/captures/dexpi/sheet_instruments.xml");
    let capture = std::fs::read_to_string(&path).expect("the capture");
    let theirs = azoth_dexpi::reader::read(&capture).expect("reads the capture");
    assert_eq!(signatures(&ours.document), signatures(&theirs.document));
}

fn assert_schema(xml: &str) {
    let schema =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../azoth-dexpi/schema/DEXPI_XML_Schema.xsd");
    let mut child = Command::new("xmllint")
        .arg("--noout")
        .arg("--schema")
        .arg(schema)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("xmllint is part of the DEXPI gate");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(xml.as_bytes())
        .expect("writes");
    let output = child.wait_with_output().expect("waits");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_export_with_a_tee_passes_the_embedded_dexpi_schema() {
    let mut document = connected();
    let first = document.pipes[0].id.clone();
    document
        .branch_from_pipe(&first, 130.0, 150.0, Some("T-101"))
        .expect("tee");
    let report = export(&document).expect("exports");
    assert_schema(&report.xml);
}

#[test]
fn the_export_passes_the_embedded_dexpi_schema() {
    let report = export(&connected()).expect("exports");
    assert_schema(&report.xml);
}

#[test]
fn the_rich_export_passes_the_embedded_dexpi_schema() {
    let report = export(&support::rich()).expect("exports");
    assert_schema(&report.xml);
}
