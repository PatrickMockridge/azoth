//! Spec-driven tests for `eos.katz_firoozabadi_bip`.

use azoth_core::units::{cubic_meters_per_mole, kilograms_per_mole};
use azoth_eos::katz_firoozabadi_bip;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.katz_firoozabadi_bip";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::KatzFiroozabadiBipResult {
    katz_firoozabadi_bip(
        kilograms_per_mole(common::input(case, "molar_mass")),
        cubic_meters_per_mole(common::input(case, "Vc_methane")),
        cubic_meters_per_mole(common::input(case, "Vc_heavy")),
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
                        "molar_mass" => Some(common::input(case, "molar_mass")),
                        "Vc_methane" => Some(common::input(case, "Vc_methane")),
                        "Vc_heavy" => Some(common::input(case, "Vc_heavy")),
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
