//! `azoth pnid`, end to end: the palette, an edit, both exports and an import.
//!
//! The binary is the subject; the envelopes and files are the evidence.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp(name: &str) -> String {
    std::env::temp_dir()
        .join(format!("azoth-cli-pnid-{}-{name}", std::process::id()))
        .display()
        .to_string()
}

fn azoth(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_azoth"))
        .args(args)
        .output()
        .expect("the built binary should run")
}

#[test]
fn the_palette_an_edit_and_both_exports_run() {
    let catalogue = azoth(&["pnid", "catalogue", "--json"]);
    assert!(catalogue.status.success());
    let catalogue: serde_json::Value =
        serde_json::from_slice(&catalogue.stdout).expect("the catalogue is JSON");
    assert_eq!(catalogue["symbols"].as_array().unwrap().len(), 143);

    let command =
        r#"{"command":"place","dexpi_class":"CentrifugalPump","x":100.0,"y":150.0,"tag":"P-101"}"#;
    let edit = azoth(&["pnid", "edit", "--command", command, "--json"]);
    assert!(
        edit.status.success(),
        "{}",
        String::from_utf8_lossy(&edit.stderr)
    );
    let envelope: serde_json::Value =
        serde_json::from_slice(&edit.stdout).expect("the envelope is JSON");
    assert_eq!(envelope["counts"]["items"], 1);
    assert_eq!(envelope["drawing"]["items"][0]["tag"], "P-101");

    let dexpi = temp("sheet.dexpi.xml");
    let export = azoth(&["pnid", "export", "--format", "dexpi", "--out", &dexpi]);
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let xml = std::fs::read_to_string(&dexpi).expect("the DEXPI file");
    assert!(xml.contains("Core/EngineeringModel"));

    let dxf = temp("sheet.dxf");
    let export = azoth(&["pnid", "export", "--format", "dxf", "--out", &dxf]);
    assert!(
        export.status.success(),
        "{}",
        String::from_utf8_lossy(&export.stderr)
    );
    let dxf = std::fs::read_to_string(&dxf).expect("the DXF file");
    assert!(dxf.contains("AC1015"));
    assert!(dxf.contains("EOF"));

    let check = azoth(&["pnid", "check", "--json"]);
    assert!(check.status.success());
    let check: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(check["issues"].as_array().is_some());
}

#[test]
fn a_proteus_file_imports_to_the_native_toml() {
    let xml = root()
        .join("validation/openpnid/captures/proteus/sheet_instruments.xml")
        .display()
        .to_string();
    let toml = temp("imported.pnid.toml");
    let import = azoth(&["pnid", "import", "--input", &xml, "--out", &toml, "--json"]);
    assert!(
        import.status.success(),
        "{}",
        String::from_utf8_lossy(&import.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&import.stdout).unwrap();
    assert_eq!(report["items"], 9);
    assert_eq!(report["bubbles"], 4);
    let text = std::fs::read_to_string(&toml).expect("the TOML");
    assert!(text.contains("schema_version = 1"));
    assert!(text.contains("FT-101"));
}

#[test]
fn a_flowsheet_becomes_a_rendered_and_reconciled_sheet() {
    let flowsheet = root()
        .join("specs/flowsheets/demo.toml")
        .display()
        .to_string();
    let native = temp("generated.pnid.toml");
    let report_path = temp("generated.report.json");
    let generated = azoth(&[
        "pnid",
        "from-flowsheet",
        "--flowsheet",
        &flowsheet,
        "--sheet",
        "a1",
        "--drawing-no",
        "AZ-DEMO-PFD-001",
        "--revision",
        "A",
        "--out",
        &native,
        "--report",
        &report_path,
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report_path).unwrap()).unwrap();
    assert_eq!(report["items"], 6);
    assert_eq!(report["pipes"], 6);
    assert_eq!(report["unmapped_units"].as_array().unwrap().len(), 0);

    let rendered = azoth(&[
        "pnid",
        "render",
        "--input",
        &native,
        "--out",
        &temp("generated.svg"),
    ]);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let svg = std::fs::read_to_string(temp("generated.svg")).unwrap();
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("AZ-DEMO-PFD-001"));

    let reconciling = azoth(&[
        "pnid",
        "reconcile",
        "--input",
        &native,
        "--flowsheet",
        &flowsheet,
    ]);
    assert!(reconciling.status.success());
    assert!(String::from_utf8_lossy(&reconciling.stdout).contains("agree"));
}
