//! Spec-driven tests for `eos.co2_srk_density`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::co2_srk_density;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.co2_srk_density";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::Co2SrkDensityResult {
    co2_srk_density(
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
                for (name, got) in [
                    ("density_kg_per_m3", result.density_kg_per_m3.value),
                    ("z_factor", result.z_factor),
                    ("molar_volume", result.molar_volume.value),
                ] {
                    if let Some(want) = case.expected_value(name) {
                        common::assert_close(
                            got,
                            want,
                            case.tolerance,
                            &format!("{}::{} ({name})", spec.id, case.id),
                        );
                    }
                }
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
