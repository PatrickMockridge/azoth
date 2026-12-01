//! Spec-driven tests for `eos.co2_sulfuric_acid_kij`.

use azoth_core::units::kelvins;
use azoth_eos::co2_sulfuric_acid_kij;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.co2_sulfuric_acid_kij";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::Co2SulfuricAcidKijResult {
    co2_sulfuric_acid_kij(kelvins(common::input(case, "T")))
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
            }
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(
        executed >= 2,
        "expected several active cases, ran {executed}"
    );
}
