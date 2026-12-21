//! A multi-sheet set as one combined Plant/Diagram DEXPI 2.0.1 package.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use azoth_dexpi::model::{Child, ComponentChild, Document, Object};
use azoth_pnid::dexpi::export_set;
use azoth_pnid::model::{ConnectOptions, PnidDocument};

fn sheet(id: &str) -> PnidDocument {
    let mut document = PnidDocument::blank();
    document.id = id.to_string();
    document.title_block.drawing_no = id.to_string();
    document
        .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
        .unwrap();
    document
        .place("GateValve", 160.0, 150.0, Some("XV-101"), 0.0)
        .unwrap();
    document
        .place("StorageTank", 240.0, 150.0, Some("T-101"), 0.0)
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
            "GateValve-1",
            "in",
            &options,
        )
        .unwrap();
    document
        .connect("GateValve-1", "out", "StorageTank-1", "in", &options)
        .unwrap();
    document
}

fn visit(object: &Object, types: &mut BTreeMap<String, usize>, ids: &mut BTreeSet<String>) {
    *types.entry(object.ty.clone()).or_default() += 1;
    if let Some(id) = &object.id {
        ids.insert(id.clone());
    }
    for child in &object.children {
        match child {
            Child::Object(inner) => visit(inner, types, ids),
            Child::Components(components) => {
                for entry in &components.children {
                    if let ComponentChild::Object(inner) = entry {
                        visit(inner, types, ids);
                    }
                }
            }
            Child::Data(_) | Child::References(_) => {}
        }
    }
}

fn inventory(document: &Document) -> (BTreeMap<String, usize>, BTreeSet<String>) {
    let mut types = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for child in &document.model.children {
        if let Child::Object(object) = child {
            visit(object, &mut types, &mut ids);
        }
    }
    (types, ids)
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
fn two_sheets_export_as_one_plant_and_one_combined_diagram() {
    let first = sheet("PID-101");
    let second = sheet("PID-102");
    let report = export_set(&[&first, &second]).expect("exports");
    assert_schema(&report.xml);
    let read = azoth_dexpi::reader::read(&report.xml).expect("reads its own export");
    let (types, ids) = inventory(&read.document);
    assert_eq!(types.get("Core/EngineeringModel"), Some(&1));
    assert_eq!(types.get("Plant/PlantModel"), Some(&1));
    assert_eq!(types.get("Core/Diagram.Diagram"), Some(&1));
    let _ = ids;
    // Both sheets' equipment are in the one merged plant.
    let pump_count = report
        .xml
        .matches("type=\"Plant/ProcessEquipment.CentrifugalPump\"")
        .count();
    assert_eq!(pump_count, 2);
    // The diagram spans both sheets with a gap, so its MaxX exceeds one sheet.
    assert!(
        report.xml.contains("<Double>940.0</Double>"),
        "the combined diagram keeps both sheet widths"
    );
    // Identical shapes are catalogued once.
    let shapes = report.xml.matches("type=\"Core/Diagram.Shape\"").count();
    assert!(shapes > 0);
    let single = export_set(&[&first]).expect("single export");
    let single_read = azoth_dexpi::reader::read(&single.xml).expect("reads");
    let (single_types, _) = inventory(&single_read.document);
    assert_eq!(
        single_types.get("Core/Diagram.Shape"),
        types.get("Core/Diagram.Shape")
    );
}

#[test]
fn a_single_sheet_set_is_the_single_sheet_export() {
    let first = sheet("PID-101");
    let set = export_set(&[&first]).expect("exports");
    let single = azoth_pnid::dexpi::export(&first).expect("exports");
    assert_eq!(set.xml, single.xml);
}
