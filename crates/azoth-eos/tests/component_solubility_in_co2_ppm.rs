//! Spec-driven tests for `eos.component_solubility_in_co2_ppm`.

use azoth_eos::component_solubility_in_co2_ppm;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.component_solubility_in_co2_ppm";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ComponentSolubilityInCo2PpmResult {
    component_solubility_in_co2_ppm(
        common::input_str(case, "component"),
        common::input_str(case, "source_acid"),
        common::input(case, "acid_weight_percent"),
        common::input(case, "water_weight_percent"),
        common::input(case, "T"),
        common::input(case, "P"),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");
    for case in spec.cases {
        let result = call(case);
        common::assert_close(
            result.ppm,
            case.expected_value("ppm").expect("ppm"),
            case.tolerance,
            &format!("{}::{} (ppm)", spec.id, case.id),
        );
        common::assert_consistent(&result, &format!("{}::{}", spec.id, case.id));
    }
}
