//! Spec-driven tests for the `eos.genrtl_modified_activity_coefficients` model.

use azoth_eos::{GenrtlRule, genrtl_modified_activity_coefficients, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.genrtl_modified_activity_coefficients";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::GenrtlModifiedActivityCoefficientsResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let rule: GenrtlRule = case.string("rule").expect("rule").parse().expect("valid");
    genrtl_modified_activity_coefficients(
        &components,
        rule,
        common::input(case, "T"),
        case.vector("x").expect("x"),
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
        for (name, actual) in [("gamma", &result.gamma), ("ln_gamma", &result.ln_gamma)] {
            let expected = case
                .expected_vector(name)
                .unwrap_or_else(|| panic!("the case declares {name}"));
            assert_eq!(actual.len(), expected.len(), "{context}: {name} length");
            for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
                common::assert_close(
                    *got,
                    *want,
                    case.tolerance,
                    &format!("{context} ({name}[{index}])"),
                );
            }
        }
        common::assert_consistent(&result, context);
    }
}
