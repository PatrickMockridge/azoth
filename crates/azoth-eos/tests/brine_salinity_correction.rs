//! Spec-driven tests for `eos.brine_salinity_correction`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::brine_salinity_correction;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.brine_salinity_correction";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::BrineSalinityCorrectionResult {
    brine_salinity_correction(
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        common::input(case, "salinity"),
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
                    result.density_ratio,
                    common::expected(case, "density_ratio"),
                    case.tolerance,
                    &format!("{}::{} (density_ratio)", spec.id, case.id),
                );
                common::assert_close(
                    result.viscosity_ratio,
                    common::expected(case, "viscosity_ratio"),
                    case.tolerance,
                    &format!("{}::{} (viscosity_ratio)", spec.id, case.id),
                );
                common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
                        "salinity" => Some(common::input(case, "salinity")),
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
