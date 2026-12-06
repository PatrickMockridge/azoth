//! Spec-driven tests for `eos.sulfur_allotrope_distribution`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::spec_gen;
use azoth_eos::sulfur_allotrope_distribution;
use azoth_test_support as common;

const CALC_ID: &str = "eos.sulfur_allotrope_distribution";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SulfurAllotropeDistributionResult {
    sulfur_allotrope_distribution(
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "sulfur_partial_pressure")),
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
                    ("s2_fraction", result.s2_fraction),
                    ("s3_fraction", result.s3_fraction),
                    ("s4_fraction", result.s4_fraction),
                    ("s5_fraction", result.s5_fraction),
                    ("s6_fraction", result.s6_fraction),
                    ("s7_fraction", result.s7_fraction),
                    ("s8_fraction", result.s8_fraction),
                    ("mean_sulfur_atoms", result.mean_sulfur_atoms),
                ] {
                    if let Some(expected) = case.expected_value(field) {
                        common::assert_close(value, expected, case.tolerance, context);
                    }
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "sulfur_partial_pressure" => {
                            Some(common::input(case, "sulfur_partial_pressure"))
                        }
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
