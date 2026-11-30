//! Spec-driven tests for the `characterization.refinery_viscosity_binary_target` model.

use azoth_characterization::{
    RefineryViscosityBinaryTargetResult, model_gen, refinery_viscosity_binary_target,
};
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, square_meters_per_second};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_viscosity_binary_target";

fn call(case: &TestCase) -> RefineryViscosityBinaryTargetResult {
    refinery_viscosity_binary_target(
        square_meters_per_second(common::input(case, "first_kinematic_viscosity")),
        square_meters_per_second(common::input(case, "second_kinematic_viscosity")),
        square_meters_per_second(common::input(case, "target_kinematic_viscosity")),
        kelvins(common::input(case, "temperature")),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        for (name, got) in [
            (
                "first_source_mass_fraction",
                result.first_source_mass_fraction,
            ),
            (
                "second_source_mass_fraction",
                result.second_source_mass_fraction,
            ),
            (
                "viscosity_blending_number",
                result.viscosity_blending_number,
            ),
            ("kinematic_viscosity", result.kinematic_viscosity.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context}::{name}"),
            );
        }
        common::assert_consistent(&result, context);
    }
}
