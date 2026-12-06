//! Spec-driven tests for `eos.sulfur_species_data`.

use azoth_eos::spec_gen;
use azoth_eos::sulfur_species_data;
use azoth_test_support as common;

const CALC_ID: &str = "eos.sulfur_species_data";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SulfurSpeciesDataResult {
    sulfur_species_data(common::input_str(case, "allotrope"))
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
                    ("enthalpy_298", result.enthalpy_298.value),
                    ("entropy_298", result.entropy_298.value),
                    (
                        "reference_heat_capacity",
                        result.reference_heat_capacity.value,
                    ),
                ] {
                    if let Some(expected) = case.expected_value(field) {
                        common::assert_close(value, expected, case.tolerance, context);
                    }
                }
                common::assert_consistent(&result, context);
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
