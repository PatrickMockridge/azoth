//! Spec-driven tests for the `characterization.refinery_binary_blend_plan` model.

use azoth_characterization::{
    RefineryBinaryBlendPlanResult, model_gen, refinery_binary_blend_plan,
};
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, square_meters_per_second};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_binary_blend_plan";

fn vector(case: &TestCase, name: &str) -> Vec<f64> {
    case.vector(name).expect(name).to_vec()
}

fn call(case: &TestCase) -> RefineryBinaryBlendPlanResult {
    let viscosity: Vec<_> = case
        .vector("kinematic_viscosity")
        .expect("kinematic_viscosity")
        .iter()
        .map(|value| square_meters_per_second(*value))
        .collect();
    refinery_binary_blend_plan(
        &vector(case, "specific_gravity"),
        &vector(case, "sulfur_mass_fraction"),
        &vector(case, "nitrogen_mass_fraction"),
        &viscosity,
        kelvins(common::input(case, "temperature")),
        common::input(case, "minimum_api_gravity"),
        common::input(case, "maximum_api_gravity"),
        common::input(case, "maximum_sulfur_mass_fraction"),
        common::input(case, "maximum_nitrogen_mass_fraction"),
        square_meters_per_second(common::input(case, "minimum_kinematic_viscosity")),
        square_meters_per_second(common::input(case, "maximum_kinematic_viscosity")),
        case.input("first_source_mass_fraction"),
        case.input("first_source_cost_per_mass"),
        case.input("second_source_cost_per_mass"),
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
            ("specific_gravity", result.specific_gravity),
            ("api_gravity", result.api_gravity),
            ("sulfur_mass_fraction", result.sulfur_mass_fraction),
            ("nitrogen_mass_fraction", result.nitrogen_mass_fraction),
            ("kinematic_viscosity", result.kinematic_viscosity.value),
        ] {
            if let Some(want) = case.expected_value(name) {
                common::assert_close(got, want, case.tolerance, &format!("{context}::{name}"));
            }
        }
        if let Some(want) = case.expected_value("unit_cost_per_mass") {
            common::assert_close(
                result
                    .unit_cost_per_mass
                    .expect("the costed case states its cost"),
                want,
                case.tolerance,
                &format!("{context}::unit_cost_per_mass"),
            );
        }
        // Self-asserted: the generator does not carry a boolean into `expected`.
        assert_eq!(
            result.has_unit_cost,
            case.id != "evaluated_point",
            "{context}: has_unit_cost"
        );
        common::assert_consistent(&result, context);
    }
}
