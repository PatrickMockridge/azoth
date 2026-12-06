//! Spec-driven tests for `eos.hydride_volumetric_capacity`.

use azoth_core::units::cubic_meters;
use azoth_eos::hydride_volumetric_capacity;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.hydride_volumetric_capacity";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::HydrideVolumetricCapacityResult {
    hydride_volumetric_capacity(
        common::input(case, "hydrogen_atoms_per_formula"),
        common::input(case, "formula_units_per_cell"),
        cubic_meters(common::input(case, "cell_volume")),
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
                    result.hydrogen_density.value,
                    common::expected(case, "hydrogen_density"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "hydrogen_atoms_per_formula" => {
                            Some(common::input(case, "hydrogen_atoms_per_formula"))
                        }
                        "formula_units_per_cell" => {
                            Some(common::input(case, "formula_units_per_cell"))
                        }
                        "cell_volume" => Some(common::input(case, "cell_volume")),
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
