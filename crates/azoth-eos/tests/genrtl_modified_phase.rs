//! Spec-driven tests for the `eos.genrtl_modified_phase` model.

use azoth_eos::{GenrtlRule, genrtl_modified_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.genrtl_modified_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::GenrtlModifiedPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let rule: GenrtlRule = case.string("rule").expect("rule").parse().expect("valid");
    genrtl_modified_phase(
        &components,
        rule,
        common::input(case, "T"),
        common::input(case, "P"),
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
        // The fugacity coefficient carries the shared GE composition on top of this gamma;
        // it is finite for every component at both states.
        assert_eq!(
            result.ln_phi.len(),
            result.gamma.len(),
            "{context}: ln_phi length"
        );
        assert!(
            result.ln_phi.iter().all(|value| value.is_finite()),
            "{context}: ln_phi"
        );
        common::assert_consistent(&result, context);
    }
}
