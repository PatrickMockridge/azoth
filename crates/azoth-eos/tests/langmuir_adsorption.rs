//! Spec-driven tests for `eos.langmuir_adsorption`.

use azoth_core::AzothError;
use azoth_core::units::{bars, kelvins};
use azoth_eos::langmuir_adsorption;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.langmuir_adsorption";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::LangmuirAdsorptionResult {
    langmuir_adsorption(
        common::input_str(case, "component"),
        case.string("solid"),
        bars(common::input(case, "partial_pressure")),
        kelvins(common::input(case, "T")),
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
                    ("coverage", result.coverage),
                    ("q_max", result.q_max.value),
                    ("heat_of_adsorption", result.heat_of_adsorption.value),
                    ("reference_temperature", result.reference_temperature.value),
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
        executed >= 4,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn a_negative_partial_pressure_is_refused() {
    let error = langmuir_adsorption("CO2", Some("Zeolite 13X"), bars(-1.0), kelvins(298.15))
        .expect_err("a negative partial pressure is not a state");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_zero_temperature_is_refused() {
    let error = langmuir_adsorption("CO2", Some("Zeolite 13X"), bars(1.0), kelvins(0.0))
        .expect_err("zero kelvin makes the van't Hoff exponent infinite");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn an_absent_pair_answers_the_class_defaults() {
    let result = langmuir_adsorption("CO2", Some("NOPE"), bars(1.0), kelvins(298.15))
        .expect("the class's default path is a value, not a refusal");
    assert!(!result.parameters_found);
    assert!((result.q_max.value - 5.0).abs() < 1e-12);
    assert!((result.surface_excess.value - 0.454_545_454_545_454_6).abs() < 1e-12);
}

#[test]
fn a_table_row_reports_itself_found() {
    let result = langmuir_adsorption("CO2", Some("Zeolite 13X"), bars(1.0), kelvins(298.15))
        .expect("a table row computes");
    assert!(result.parameters_found);
    assert!((result.q_max.value - 7.2).abs() < 1e-12);
}
