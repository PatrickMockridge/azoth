//! Spec-driven tests for the `eos.ge_unifac_umrpru_phase` model.

use azoth_eos::{ge_unifac_umrpru_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.ge_unifac_umrpru_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::GeUnifacUmrpruPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    ge_unifac_umrpru_phase(
        &components,
        case.string("parameters").expect("parameters"),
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
            for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
                common::assert_close(
                    *got,
                    *want,
                    case.tolerance,
                    &format!("{context} ({name}[{index}])"),
                );
            }
        }
        assert_eq!(
            result.ln_phi.len(),
            result.gamma.len(),
            "{context}: ln_phi length"
        );
        common::assert_consistent(&result, context);
    }
}
