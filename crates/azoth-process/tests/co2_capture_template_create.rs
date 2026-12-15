//! `co2_capture_template_plan`, against the rows of
//! `validation/neqsim/captures/co2_capture_template_create_probe.tsv`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use azoth_core::units::{kelvins, kilograms_per_second, pascals};
use azoth_process::{
    Co2CaptureBasis, Flowsheet, co2_capture_template_plan, load_palette, preflight,
};

fn capture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../validation/neqsim/captures/co2_capture_template_create_probe.tsv")
}

fn capture() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(capture_path()).expect("the create capture reads");
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn number(capture: &BTreeMap<String, String>, key: &str) -> f64 {
    capture
        .get(key)
        .unwrap_or_else(|| panic!("capture has no `{key}`"))
        .parse()
        .unwrap_or_else(|error| panic!("{key}: {error}"))
}

fn text<'a>(capture: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    capture
        .get(key)
        .unwrap_or_else(|| panic!("capture has no `{key}`"))
        .as_str()
}

fn close(actual: f64, expected: f64, what: &str) {
    let scale = 1.0_f64.max(actual.abs()).max(expected.abs());
    assert!(
        (actual - expected).abs() <= 1.0e-12 * scale,
        "{what}: {actual} vs {expected} (relative {})",
        (actual - expected).abs() / scale
    );
}

fn explicit_feed() -> (Vec<String>, Vec<f64>) {
    (
        vec![
            "nitrogen".to_string(),
            "CO2".to_string(),
            "water".to_string(),
        ],
        vec![0.75, 0.15, 0.10],
    )
}

fn explicit_basis() -> Co2CaptureBasis {
    let (feed_components, feed_z) = explicit_feed();
    Co2CaptureBasis {
        feed_components,
        feed_z,
        feed_pressure: Some(pascals(1.1e5)),
        feed_temperature: Some(kelvins(313.15)),
        feed_flow_rate: Some(kilograms_per_second(100_000.0 / 3600.0)),
        ..Co2CaptureBasis::default()
    }
}

fn fallback_basis() -> Co2CaptureBasis {
    let (feed_components, feed_z) = explicit_feed();
    Co2CaptureBasis {
        feed_components,
        feed_z,
        ..Co2CaptureBasis::default()
    }
}

fn custom_basis() -> Co2CaptureBasis {
    let (feed_components, feed_z) = explicit_feed();
    Co2CaptureBasis {
        feed_components,
        feed_z,
        feed_pressure: Some(pascals(2.0e5)),
        feed_temperature: Some(kelvins(300.0)),
        feed_flow_rate: Some(kilograms_per_second(50_000.0 / 3600.0)),
        amine_type: Some("MEA".to_string()),
        amine_concentration: Some(0.30),
        reboiler_temperature: Some(kelvins(130.0 + 273.15)),
        lean_amine_temperature: Some(kelvins(50.0 + 273.15)),
        co2_removal_target: Some(0.80),
        absorber_stages: Some(12),
    }
}

fn normalised_instance(name: &str) -> &'static str {
    match name {
        "CO2 Absorber" => "co2_absorber",
        "Rich Amine Valve" => "rich_amine_valve",
        "Rich Amine Flash Drum" => "rich_amine_flash_drum",
        "Rich Amine Heater" => "rich_amine_heater",
        "Regenerator Reboiler" => "regenerator_reboiler",
        "Regenerator" => "regenerator",
        "Lean Amine Pump" => "lean_amine_pump",
        "Lean Amine Cooler" => "lean_amine_cooler",
        other => panic!("unexpected captured unit `{other}`"),
    }
}

fn normalised_unit(captured_type: &str) -> &'static str {
    match captured_type {
        "SimpleTEGAbsorber" => "unit_ops.simple_teg_absorber",
        "ThrottlingValve" => "unit_ops.throttling_valve",
        "Separator" => "unit_ops.separator",
        "Heater" => "unit_ops.heater",
        "Pump" => "unit_ops.pump",
        "Cooler" => "unit_ops.cooler",
        other => panic!("unexpected captured unit type `{other}`"),
    }
}

fn assert_input_matches_capture(
    input: &azoth_process::Input,
    capture: &BTreeMap<String, String>,
    scenario: &str,
    prefix: &str,
) {
    close(
        input.n,
        number(
            capture,
            &format!("{scenario}.{prefix}.stream.molar_rate_mol_per_sec"),
        ),
        &format!("{scenario} {prefix} n"),
    );
    close(
        input.p,
        number(
            capture,
            &format!("{scenario}.{prefix}.stream.pressure_bara"),
        ) * 1.0e5,
        &format!("{scenario} {prefix} P"),
    );
    close(
        input.t,
        number(capture, &format!("{scenario}.{prefix}.stream.temperature")),
        &format!("{scenario} {prefix} T"),
    );
    let count = number(
        capture,
        &format!("{scenario}.{prefix}.stream.component_count"),
    ) as usize;
    assert_eq!(
        input.components.len(),
        count,
        "{scenario} {prefix} component count"
    );
    assert_eq!(input.z.len(), count, "{scenario} {prefix} z length");
    for index in 0..count {
        let base = format!("{scenario}.{prefix}.stream.component.{index}");
        assert_eq!(
            input.components[index],
            text(capture, &format!("{base}.name")),
            "{scenario} {prefix} component {index} name"
        );
        close(
            input.z[index],
            number(capture, &format!("{base}.z")),
            &format!("{scenario} {prefix} component {index} z"),
        );
        close(
            input.n * input.z[index],
            number(capture, &format!("{base}.moles")),
            &format!("{scenario} {prefix} component {index} moles"),
        );
    }
}

fn parameter<'a>(flowsheet: &'a Flowsheet, id: &str, name: &str) -> &'a toml::Value {
    flowsheet
        .instances
        .iter()
        .find(|instance| instance.id == id)
        .unwrap_or_else(|| panic!("instance `{id}`"))
        .parameters
        .get(name)
        .unwrap_or_else(|| panic!("instance `{id}` has no `{name}`"))
}

fn float_parameter(flowsheet: &Flowsheet, id: &str, name: &str) -> f64 {
    parameter(flowsheet, id, name)
        .as_float()
        .unwrap_or_else(|| panic!("`{id}.{name}` is not a float"))
}

fn assert_plan_matches_capture(basis: &Co2CaptureBasis, scenario: &str) {
    let capture = capture();
    let plan = co2_capture_template_plan(basis).expect("the basis builds");
    let flowsheet = &plan.flowsheet;

    assert_eq!(
        number(&capture, &format!("{scenario}.unit_count")) as usize,
        10
    );
    assert_eq!(flowsheet.inputs.len(), 2);
    assert_eq!(flowsheet.inputs[0].name, "feed_gas");
    assert_eq!(flowsheet.inputs[1].name, "lean_amine");
    assert_input_matches_capture(&flowsheet.inputs[0], &capture, scenario, "unit.0");
    assert_input_matches_capture(&flowsheet.inputs[1], &capture, scenario, "unit.1");
    assert_eq!(
        text(&capture, &format!("{scenario}.unit.0.stream.name")),
        "Feed Gas"
    );
    assert_eq!(
        text(&capture, &format!("{scenario}.unit.1.stream.name")),
        "Lean Amine"
    );

    assert_eq!(flowsheet.instances.len(), 8);
    for (offset, instance) in flowsheet.instances.iter().enumerate() {
        let index = offset + 2;
        let prefix = format!("{scenario}.unit.{index}");
        assert_eq!(
            instance.id,
            normalised_instance(text(&capture, &format!("{prefix}.name"))),
            "{scenario} instance {offset} id"
        );
        assert_eq!(
            instance.unit,
            normalised_unit(text(&capture, &format!("{prefix}.type"))),
            "{scenario} instance {offset} unit"
        );
    }

    // The capture's stream identities are the two boundary inputs and the equipment wiring.
    assert_eq!(
        text(&capture, &format!("{scenario}.absorber.same_gas_in")),
        "true"
    );
    assert_eq!(
        text(&capture, &format!("{scenario}.absorber.same_solvent_in")),
        "true"
    );
    assert_eq!(
        text(
            &capture,
            &format!("{scenario}.absorber.same_solvent_out_to_valve")
        ),
        "true"
    );
    let connections: Vec<(String, String)> = flowsheet
        .connections
        .iter()
        .map(|connection| (connection.from.clone(), connection.to.clone()))
        .collect();
    let expected: Vec<(String, String)> = vec![
        ("feed_gas", "co2_absorber.gas_in"),
        ("lean_amine", "co2_absorber.solvent_in"),
        ("co2_absorber.gas_out", "treated_gas"),
        ("co2_absorber.solvent_out", "rich_amine_valve.inlet"),
        ("rich_amine_valve.outlet", "rich_amine_flash_drum.feed"),
        ("rich_amine_flash_drum.vapour", "flash_gas"),
        ("rich_amine_flash_drum.liquid", "rich_amine_heater.inlet"),
        ("rich_amine_heater.outlet", "regenerator_reboiler.inlet"),
        ("regenerator_reboiler.outlet", "regenerator.feed"),
        ("regenerator.vapour", "co2_product"),
        ("regenerator.liquid", "lean_amine_pump.inlet"),
        ("lean_amine_pump.outlet", "lean_amine_cooler.inlet"),
        ("lean_amine_cooler.outlet", "cooled_lean_amine"),
    ]
    .into_iter()
    .map(|(from, to)| (from.to_string(), to.to_string()))
    .collect();
    assert_eq!(connections, expected, "{scenario} connections");
    assert_eq!(
        flowsheet.products,
        vec![
            "treated_gas".to_string(),
            "flash_gas".to_string(),
            "co2_product".to_string(),
            "cooled_lean_amine".to_string()
        ]
    );

    let stages = parameter(flowsheet, "co2_absorber", "number_of_stages")
        .as_integer()
        .expect("stages is an integer");
    assert_eq!(
        stages as f64,
        number(&capture, &format!("{scenario}.unit.2.getNumberOfStages")),
        "{scenario} stages"
    );
    close(
        float_parameter(flowsheet, "rich_amine_valve", "outlet_pressure"),
        number(&capture, &format!("{scenario}.unit.3.getOutletPressure")) * 1.0e5,
        &format!("{scenario} valve pressure"),
    );
    for id in ["rich_amine_flash_drum", "regenerator"] {
        close(float_parameter(flowsheet, id, "pressure_drop"), 0.0, id);
        close(float_parameter(flowsheet, id, "gas_in_liquid"), 0.0, id);
    }
    close(
        float_parameter(flowsheet, "rich_amine_heater", "outlet_temperature"),
        number(
            &capture,
            &format!("{scenario}.unit.5.getSpecifiedOutletTemperature"),
        ),
        &format!("{scenario} rich heater temperature"),
    );
    close(
        float_parameter(flowsheet, "regenerator_reboiler", "outlet_temperature"),
        number(
            &capture,
            &format!("{scenario}.unit.6.getSpecifiedOutletTemperature"),
        ),
        &format!("{scenario} reboiler temperature"),
    );
    close(
        float_parameter(flowsheet, "lean_amine_pump", "outlet_pressure"),
        number(
            &capture,
            &format!("{scenario}.unit.8.declared.outlet_pressure_bara"),
        ) * 1.0e5,
        &format!("{scenario} pump pressure"),
    );
    close(
        float_parameter(flowsheet, "lean_amine_pump", "isentropic_efficiency"),
        number(
            &capture,
            &format!("{scenario}.unit.8.getIsentropicEfficiency"),
        ),
        &format!("{scenario} pump efficiency"),
    );
    close(
        float_parameter(flowsheet, "lean_amine_cooler", "outlet_temperature"),
        number(
            &capture,
            &format!("{scenario}.unit.9.getSpecifiedOutletTemperature"),
        ),
        &format!("{scenario} cooler temperature"),
    );

    assert!(plan.preflight.valid, "{scenario} plan validates");
    assert!(!plan.preflight.runnable, "{scenario} plan is not runnable");
    assert!(plan.preflight.diagnostics.is_empty());
    assert_eq!(plan.preflight.unimplemented.len(), 1);
    let unimplemented = &plan.preflight.unimplemented[0];
    assert_eq!(unimplemented.instance, "co2_absorber");
    assert_eq!(unimplemented.unit, "unit_ops.simple_teg_absorber");
    assert_eq!(unimplemented.neqsim_class, "SimpleTEGAbsorber");
    assert!(
        unimplemented.reason.contains("SimpleTEGAbsorber"),
        "{}",
        unimplemented.reason
    );

    let toml = plan.to_toml().expect("the plan serialises");
    let reread = Flowsheet::from_toml(&toml).expect("the TOML reads");
    assert_eq!(reread, *flowsheet);
    assert_eq!(reread.to_toml().expect("canonical again"), toml);
    let palette =
        load_palette(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../specs/unit_ops"))
            .expect("the palette loads");
    assert_eq!(preflight(flowsheet, &palette), plan.preflight);
}

#[test]
fn explicit_and_fallback_bases_match_the_capture() {
    assert_plan_matches_capture(&explicit_basis(), "explicit_defaults");
    assert_plan_matches_capture(&fallback_basis(), "default_fallbacks");
}

#[test]
fn custom_basis_matches_the_capture() {
    assert_plan_matches_capture(&custom_basis(), "custom_basis");
}

#[test]
fn unrepresentable_bases_are_refused() {
    let refused = [
        Co2CaptureBasis {
            feed_components: vec![],
            feed_z: vec![],
            ..explicit_basis()
        },
        Co2CaptureBasis {
            feed_z: vec![0.75, 0.15],
            ..explicit_basis()
        },
        Co2CaptureBasis {
            feed_z: vec![0.75, -0.15, 0.40],
            ..explicit_basis()
        },
        Co2CaptureBasis {
            feed_z: vec![0.0, 0.0, 0.0],
            ..explicit_basis()
        },
        Co2CaptureBasis {
            feed_components: vec!["not-a-component".to_string()],
            feed_z: vec![1.0],
            ..explicit_basis()
        },
        Co2CaptureBasis {
            amine_concentration: Some(0.0),
            ..explicit_basis()
        },
        Co2CaptureBasis {
            amine_concentration: Some(1.1),
            ..explicit_basis()
        },
        Co2CaptureBasis {
            absorber_stages: Some(0),
            ..explicit_basis()
        },
        Co2CaptureBasis {
            reboiler_temperature: Some(kelvins(-1.0)),
            ..explicit_basis()
        },
        Co2CaptureBasis {
            reboiler_temperature: Some(kelvins(10.0)),
            ..explicit_basis()
        },
        Co2CaptureBasis {
            co2_removal_target: Some(f64::NAN),
            ..explicit_basis()
        },
    ];
    for basis in refused {
        assert!(
            co2_capture_template_plan(&basis).is_err(),
            "basis should be refused: {basis:?}"
        );
    }
}
