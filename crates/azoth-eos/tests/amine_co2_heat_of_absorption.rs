//! Spec-driven tests for `eos.amine_co2_heat_of_absorption`.

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::amine_co2_heat_of_absorption;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.amine_co2_heat_of_absorption";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::AmineCo2HeatOfAbsorptionResult {
    amine_co2_heat_of_absorption(
        case.string("amine_type")
            .expect("the case states amine_type"),
        common::input(case, "amine_mass_fraction"),
        common::input(case, "co2_loading"),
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
                common::assert_close(
                    result.heat.value,
                    common::expected(case, "heat"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "amine_mass_fraction" => Some(common::input(case, "amine_mass_fraction")),
                        "co2_loading" => Some(common::input(case, "co2_loading")),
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
        executed >= 2,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn an_unknown_amine_is_refused() {
    let error = amine_co2_heat_of_absorption("tea", 0.3, 0.4, kelvins(313.15))
        .expect_err("the class's AmineType has four values");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn a_nonpositive_temperature_is_refused() {
    let error = amine_co2_heat_of_absorption("mea", 0.3, 0.4, kelvins(0.0))
        .expect_err("zero Kelvin is not a state");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
