//! `azoth template` - the typed CO2 capture plan, as canonical TOML and JSON.

use std::process::Command;

fn azoth(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_azoth"))
        .args(args)
        .output()
        .expect("the built binary should run")
}

#[test]
fn template_prints_canonical_toml_and_reports_preflight_on_stderr() {
    let output = azoth(&[
        "template",
        "--feed-components",
        "nitrogen,CO2,water",
        "--feed-z",
        "0.75,0.15,0.10",
        "--feed-pressure",
        "110000",
        "--feed-temperature",
        "313.15",
        "--feed-flow-rate",
        "27.77777777777778",
    ]);
    assert!(output.status.success(), "the plan should build");
    let stdout = String::from_utf8(output.stdout).expect("utf-8");
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    let document: toml::Value = toml::from_str(&stdout).expect("stdout is canonical TOML");
    assert_eq!(
        document["id"].as_str(),
        Some("flowsheets.co2_capture_template")
    );
    let inputs = document["inputs"].as_array().expect("inputs");
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs[0]["name"].as_str(), Some("feed_gas"));
    assert_eq!(
        inputs[1]["components"]
            .as_array()
            .expect("components")
            .len(),
        3
    );
    let instances = document["instances"].as_array().expect("instances");
    assert_eq!(instances.len(), 8);
    assert_eq!(
        instances[0]["unit"].as_str(),
        Some("unit_ops.simple_teg_absorber")
    );
    let absorber = instances[0]["parameters"].as_table().expect("parameters");
    assert_eq!(absorber["number_of_stages"].as_integer(), Some(20));
    assert!(
        stderr.contains("plan is not runnable") && stderr.contains("SimpleTEGAbsorber"),
        "{stderr}"
    );
}

#[test]
fn template_json_carries_the_toml_and_preflight() {
    let output = azoth(&[
        "template",
        "--feed-components",
        "nitrogen,CO2,water",
        "--feed-z",
        "0.75,0.15,0.10",
        "--json",
    ]);
    assert!(output.status.success(), "the plan should build");
    let document: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(
        document["flowsheet_id"].as_str(),
        Some("flowsheets.co2_capture_template")
    );
    let toml = document["toml"].as_str().expect("toml text");
    let parsed: toml::Value = toml::from_str(toml).expect("the embedded TOML parses");
    assert_eq!(parsed["inputs"][0]["P"].as_float(), Some(150000.0));
    assert_eq!(document["preflight"]["valid"].as_bool(), Some(true));
    assert_eq!(document["preflight"]["runnable"].as_bool(), Some(false));
    let unimplemented = document["preflight"]["unimplemented"]
        .as_array()
        .expect("unimplemented");
    assert_eq!(unimplemented.len(), 1);
    assert_eq!(unimplemented[0]["instance"].as_str(), Some("co2_absorber"));
    assert_eq!(
        unimplemented[0]["neqsim_class"].as_str(),
        Some("SimpleTEGAbsorber")
    );
}

#[test]
fn template_refuses_an_unrepresentable_basis() {
    let output = azoth(&[
        "template",
        "--feed-components",
        "nitrogen,CO2",
        "--feed-z",
        "0.75,0.15,0.10",
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(
        stderr.contains("composition has 3 entries against 2 components"),
        "{stderr}"
    );
}
