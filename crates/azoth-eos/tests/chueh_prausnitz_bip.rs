//! Spec-driven tests for `eos.chueh_prausnitz_bip`.

use azoth_core::units::cubic_meters_per_mole;
use azoth_eos::chueh_prausnitz_bip;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.chueh_prausnitz_bip";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ChuehPrausnitzBipResult {
    // `exponent` is optional and a case that states none is asking for the source's
    // two-argument form, `3.0`.
    chueh_prausnitz_bip(
        cubic_meters_per_mole(common::input(case, "Vc1")),
        cubic_meters_per_mole(common::input(case, "Vc2")),
        case.input("exponent"),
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
                        "Vc1" => Some(common::input(case, "Vc1")),
                        "Vc2" => Some(common::input(case, "Vc2")),
                        "exponent" => case.input("exponent"),
                        "kij" => Some(result.kij),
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
        executed >= 5,
        "expected several active cases, ran {executed}"
    );
}
