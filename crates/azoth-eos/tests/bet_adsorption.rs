//! Spec-driven tests for `eos.bet_adsorption`.

use azoth_core::AzothError;
use azoth_core::units::{bars, kelvins, kilograms_per_mole};
use azoth_eos::bet_adsorption;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.bet_adsorption";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::BetAdsorptionResult {
    bet_adsorption(
        common::input_str(case, "component"),
        bars(common::input(case, "partial_pressure")),
        kelvins(common::input(case, "T")),
        bars(common::input(case, "saturation_pressure")),
        case.string("solid"),
        case.input("max_layers"),
        case.input("molar_mass").map(kilograms_per_mole),
    )
    .unwrap_or_else(|e| panic!("test `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = common::spec(spec_gen::specs(), CALC_ID);
    common::assert_skips_are_explained(spec);

    let mut executed = 0;
    for case in spec.all_tests() {
        if !case.is_active() {
            continue;
        }
        match case.kind {
            "worked_example" | "reference" => {
                let result = call(case);
                let context = &format!("{}::{}", spec.id, case.id);
                for (field, value) in [
                    ("surface_excess", result.surface_excess.value),
                    ("number_of_layers", result.number_of_layers),
                    ("q_monolayer", result.q_monolayer.value),
                    ("c_bet", result.c_bet),
                    ("relative_pressure", result.relative_pressure),
                ] {
                    if let Some(expected) = case.expected_value(field) {
                        common::assert_close(
                            value,
                            expected,
                            case.tolerance,
                            &format!("{context}::{field}"),
                        );
                    }
                }
                if let Some(expected) = case.flag("parameters_found") {
                    assert_eq!(
                        result.parameters_found, expected,
                        "{context}::parameters_found"
                    );
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "partial_pressure" => Some(common::input(case, "partial_pressure")),
                        "T" => Some(common::input(case, "T")),
                        "saturation_pressure" => Some(common::input(case, "saturation_pressure")),
                        "molar_mass" => case.input("molar_mass"),
                        _ => None,
                    },
                    context,
                );
            }
            "property" => match case.property {
                Some("unit_round_trip") => {}
                other => panic!("{}::{}: unhandled property {other:?}", spec.id, case.id),
            },
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(
        executed >= 5,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn a_zero_saturation_pressure_is_refused() {
    let error = bet_adsorption(
        "CO2",
        bars(1.0),
        kelvins(298.15),
        bars(0.0),
        Some("Zeolite 13X"),
        None,
        None,
    )
    .expect_err("the relative pressure divides by the saturation pressure");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_zero_temperature_is_refused() {
    let error = bet_adsorption(
        "CO2",
        bars(1.0),
        kelvins(0.0),
        bars(65.84275132619263),
        Some("Zeolite 13X"),
        None,
        None,
    )
    .expect_err("zero kelvin is not a state");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_non_integral_layer_count_is_refused() {
    let error = bet_adsorption(
        "CO2",
        bars(1.0),
        kelvins(298.15),
        bars(65.84275132619263),
        Some("Zeolite 13X"),
        Some(2.5),
        None,
    )
    .expect_err("the class's maxLayers is an int");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn the_default_path_needs_a_molar_mass() {
    let error = bet_adsorption(
        "CO2",
        bars(1.0),
        kelvins(298.15),
        bars(65.84275132619263),
        Some("NOPE"),
        None,
        None,
    )
    .expect_err("the class's default monolayer capacity reads the molar mass");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn a_table_row_reports_itself_found() {
    let result = bet_adsorption(
        "CO2",
        bars(1.0),
        kelvins(298.15),
        bars(65.84275132619263),
        Some("Zeolite 13X"),
        None,
        None,
    )
    .expect("a table row computes");
    assert!(result.parameters_found);
    assert!((result.c_bet - 250.0).abs() < 1e-12);
}
