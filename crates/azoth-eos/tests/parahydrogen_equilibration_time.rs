//! Spec-driven tests for `eos.parahydrogen_equilibration_time`.

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::parahydrogen_equilibration_time;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.parahydrogen_equilibration_time";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ParahydrogenEquilibrationTimeResult {
    parahydrogen_equilibration_time(
        kelvins(common::input(case, "T")),
        common::input_str(case, "catalyst"),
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
                    result.time.value,
                    common::expected(case, "time"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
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
fn the_no_catalyst_family_is_refused() {
    let error = parahydrogen_equilibration_time(kelvins(77.0), "none")
        .expect_err("the class's no-catalyst answer is infinite and is not published");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}
