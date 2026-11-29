//! Spec-driven tests for `eos.soreide_whitson_2026_non_aqueous_kij`.

use azoth_eos::soreide_whitson_2026_non_aqueous_kij::{Gas, soreide_whitson_2026_non_aqueous_kij};
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.soreide_whitson_2026_non_aqueous_kij";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SoreideWhitson2026NonAqueousKijResult {
    let gas: Gas = common::input_str(case, "gas")
        .parse()
        .expect("the case names a gas");
    soreide_whitson_2026_non_aqueous_kij(gas)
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
                    result.kij,
                    common::expected(case, "kij"),
                    case.tolerance,
                    &format!("{}::{} (kij)", spec.id, case.id),
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "kij" => Some(result.kij),
                        _ => None,
                    },
                    &format!("{}::{}", spec.id, case.id),
                );
            }
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(executed >= 8, "expected all eight gases, ran {executed}");
}
