//! Spec-driven tests for `eos.brine_mass_fraction`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::brine_mass_fraction;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.brine_mass_fraction";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::BrineMassFractionResult {
    brine_mass_fraction(
        common::input(case, "concentration"),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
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
                common::assert_close(
                    result.mass_fraction,
                    common::expected(case, "mass_fraction"),
                    case.tolerance,
                    &format!("{}::{} (mass_fraction)", spec.id, case.id),
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "concentration" => Some(common::input(case, "concentration")),
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
                        "mass_fraction" => Some(result.mass_fraction),
                        _ => None,
                    },
                    &format!("{}::{}", spec.id, case.id),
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
