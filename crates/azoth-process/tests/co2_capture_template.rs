//! `process.co2_capture_template`, against the rows of
//! `validation/neqsim/captures/co2_capture_template_probe.tsv`.

use azoth_core::units::kilograms_per_second;
use azoth_process::{Co2CaptureTemplateResult, co2_capture_template};

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[derive(Clone, Default)]
struct Inputs {
    amine_type: Option<&'static str>,
    feed_components: Vec<String>,
    feed_z: Option<Vec<f64>>,
    gas_flow_rate: Option<f64>,
    amine_mass_fraction: Option<f64>,
    co2_removal_target: Option<f64>,
    rich_loading: Option<f64>,
    lean_loading: Option<f64>,
}

impl Inputs {
    fn run(self) -> azoth_core::Result<Co2CaptureTemplateResult> {
        co2_capture_template(
            self.amine_type,
            &self.feed_components,
            self.feed_z.as_deref(),
            self.gas_flow_rate.map(kilograms_per_second),
            self.amine_mass_fraction,
            self.co2_removal_target,
            self.rich_loading,
            self.lean_loading,
        )
    }
}

fn close(actual: f64, expected: f64, what: &str) {
    let scale = 1.0_f64.max(actual.abs()).max(expected.abs());
    assert!(
        (actual - expected).abs() <= 1.0e-12 * scale,
        "{what}: {actual} vs {expected} ({})",
        (actual - expected).abs() / scale
    );
}

fn circulation_inputs() -> Inputs {
    Inputs {
        feed_components: names(&["nitrogen", "co2"]),
        feed_z: Some(vec![0.80, 0.20]),
        gas_flow_rate: Some(27.77777777777778),
        amine_mass_fraction: Some(0.45),
        co2_removal_target: Some(0.90),
        ..Inputs::default()
    }
}

#[test]
fn defaults_are_the_mdea_row() {
    let result = Inputs::default().run().expect("defaults resolve");
    assert_eq!(result.amine_name, "MDEA");
    close(result.typical_concentration, 0.45, "typical");
    close(result.reboiler_temperature.value, 393.15, "reboiler T");
    close(result.max_rich_loading, 0.55, "max rich");
    close(result.amine_loss.value, 4.590906673793517e-05, "amine loss");
    assert!(!result.is_applicable);
    assert_eq!(result.co2_fraction, None);
    assert_eq!(result.amine_circulation_rate, None);
    assert_eq!(result.specific_reboiler_duty, None);
}

#[test]
fn circulation_converts_units_and_matches_the_capture() {
    let result = circulation_inputs().run().expect("circulation resolves");
    assert!(result.is_applicable);
    close(result.co2_fraction.expect("fraction"), 0.20, "CO2 fraction");
    close(
        result.amine_circulation_rate.expect("rate").value,
        101.86611881527125,
        "circulation",
    );

    let no_co2 = Inputs {
        feed_components: names(&["nitrogen", "oxygen"]),
        feed_z: Some(vec![0.80, 0.20]),
        ..circulation_inputs()
    }
    .run()
    .expect("no-CO2 feed resolves");
    assert!(!no_co2.is_applicable);
    close(no_co2.co2_fraction.expect("fraction"), 0.15, "fallback");
    close(
        no_co2.amine_circulation_rate.expect("rate").value,
        76.3995891114535,
        "fallback circulation",
    );

    let carbon_dioxide = Inputs {
        feed_components: names(&["nitrogen", "carbon dioxide"]),
        feed_z: Some(vec![0.75, 0.25]),
        ..circulation_inputs()
    }
    .run()
    .expect("carbon-dioxide feed resolves");
    assert!(carbon_dioxide.is_applicable);
    close(
        carbon_dioxide.co2_fraction.expect("fraction"),
        0.25,
        "name-match fraction",
    );
    close(
        carbon_dioxide.amine_circulation_rate.expect("rate").value,
        127.33264851908918,
        "name-match circulation",
    );

    let first_match = Inputs {
        feed_components: names(&["carbon dioxide", "co2"]),
        feed_z: Some(vec![0.30, 0.10]),
        ..circulation_inputs()
    }
    .run()
    .expect("first entry resolves");
    close(
        first_match.co2_fraction.expect("fraction"),
        0.30,
        "first CO2-like component",
    );
}

#[test]
fn negative_flow_and_zero_concentration_are_the_class_branches() {
    let negative = Inputs {
        gas_flow_rate: Some(-27.77777777777778),
        ..circulation_inputs()
    }
    .run()
    .expect("negative finite flow resolves");
    close(
        negative.amine_circulation_rate.expect("rate").value,
        -101.86611881527125,
        "negative circulation",
    );

    let zero = Inputs {
        amine_mass_fraction: Some(0.0),
        ..circulation_inputs()
    }
    .run();
    let error = zero.expect_err("zero concentration is refused");
    assert!(matches!(&error, azoth_core::AzothError::OutOfRange { .. }));
    assert_eq!(error.field(), Some("amine_mass_fraction"));

    for value in [f64::NAN, f64::INFINITY] {
        let error = Inputs {
            amine_mass_fraction: Some(value),
            ..circulation_inputs()
        }
        .run()
        .expect_err("non-finite concentration is refused");
        assert!(matches!(
            &error,
            azoth_core::AzothError::InvalidInput { .. }
        ));
        assert_eq!(error.field(), Some("amine_mass_fraction"));
    }
}

#[test]
fn specific_duty_uses_the_class_floor_and_converts_to_j_per_kg() {
    let typical = Inputs {
        rich_loading: Some(0.50),
        lean_loading: Some(0.20),
        ..Inputs::default()
    }
    .run()
    .expect("duty resolves");
    close(
        typical.specific_reboiler_duty.expect("duty").value,
        3.2666666666666666e6,
        "typical duty",
    );

    let small = Inputs {
        rich_loading: Some(0.25),
        lean_loading: Some(0.22),
        ..Inputs::default()
    }
    .run()
    .expect("small delta resolves");
    close(
        small.specific_reboiler_duty.expect("duty").value,
        9799999.999999998,
        "small-delta duty",
    );

    let negative = Inputs {
        rich_loading: Some(0.18),
        lean_loading: Some(0.20),
        ..Inputs::default()
    }
    .run()
    .expect("negative delta resolves");
    close(
        negative.specific_reboiler_duty.expect("duty").value,
        9799999.999999998,
        "negative-delta duty",
    );
}

#[test]
fn parsed_rows_and_losses_cover_the_amine_table() {
    for (label, name, typical, temp, max_rich, loss) in [
        ("MEA", "MEA", 0.30, 391.15, 0.45, 6.356640009867946e-05),
        ("DEA", "DEA", 0.35, 388.15, 0.50, 5.297200008223288e-05),
        ("MDEA", "MDEA", 0.45, 393.15, 0.55, 4.590906673793517e-05),
        (
            "mdea+pz",
            "MDEA+PZ",
            0.40,
            391.15,
            0.60,
            4.590906673793517e-05,
        ),
    ] {
        let result = Inputs {
            amine_type: Some(label),
            ..Inputs::default()
        }
        .run()
        .expect("row resolves");
        assert_eq!(result.amine_name, name);
        close(result.typical_concentration, typical, "typical");
        close(result.reboiler_temperature.value, temp, "reboiler T");
        close(result.max_rich_loading, max_rich, "max rich");
        close(result.amine_loss.value, loss, "loss");
    }
    for value in ["", "unknown", "MDEA-PZ"] {
        let result = Inputs {
            amine_type: Some(value),
            ..Inputs::default()
        }
        .run()
        .expect("fallback resolves");
        assert_eq!(result.amine_name, "MDEA");
    }
    let padded = Inputs {
        amine_type: Some("  dea  "),
        ..Inputs::default()
    }
    .run()
    .expect("padded row resolves");
    assert_eq!(padded.amine_name, "DEA");
}

#[test]
fn partial_groups_and_bad_inputs_are_refused() {
    let refused = [
        Inputs {
            feed_components: names(&["nitrogen", "co2"]),
            ..Inputs::default()
        },
        Inputs {
            feed_z: Some(vec![0.80, 0.20]),
            ..Inputs::default()
        },
        Inputs {
            feed_components: names(&["nitrogen", "co2"]),
            feed_z: Some(vec![0.20]),
            ..Inputs::default()
        },
        Inputs {
            feed_components: names(&["nitrogen", "co2"]),
            feed_z: Some(vec![0.80, -0.20]),
            ..Inputs::default()
        },
        Inputs {
            feed_components: names(&["nitrogen", "co2"]),
            feed_z: Some(vec![0.0, 0.0]),
            ..Inputs::default()
        },
        Inputs {
            gas_flow_rate: Some(1.0),
            amine_mass_fraction: Some(0.45),
            co2_removal_target: Some(0.90),
            ..Inputs::default()
        },
        Inputs {
            feed_components: names(&["nitrogen", "co2"]),
            feed_z: Some(vec![0.80, 0.20]),
            gas_flow_rate: Some(1.0),
            ..Inputs::default()
        },
        Inputs {
            rich_loading: Some(0.50),
            ..Inputs::default()
        },
        Inputs {
            lean_loading: Some(0.20),
            ..Inputs::default()
        },
        Inputs {
            gas_flow_rate: Some(f64::NAN),
            ..circulation_inputs()
        },
    ];
    for case in refused {
        assert!(case.run().is_err());
    }
}
