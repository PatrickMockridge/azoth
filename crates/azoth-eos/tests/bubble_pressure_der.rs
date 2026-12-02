//! Spec-driven tests for the `eos.bubble_pressure_der` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::Cubic;
use azoth_eos::mixture::Mixture;
use azoth_eos::{bubble_pressure_der, databank, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.bubble_pressure_der";

fn mixture_of(case: &TestCase) -> Mixture {
    let cubic = match case.string("eos").unwrap_or("pr") {
        "pr" => Cubic::Pr,
        "srk" => Cubic::Srk,
        other => panic!("case `{}` names an unsupported cubic {other:?}", case.id),
    };
    databank::mixture_of(case.list("components").expect("components"), cubic, None)
        .expect("the case's components resolve")
        .0
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());

    for case in spec.cases {
        let mixture = mixture_of(case);
        let result = bubble_pressure_der(
            &mixture,
            kelvins(common::input(case, "T")),
            case.vector("x").expect("x"),
            pascals(common::input(case, "initial_pressure")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.pressure.value,
            common::expected(case, "pressure"),
            case.tolerance,
            &format!("{context} (P)"),
        );
        if let Some(expected) = case.vector("incipient") {
            for (index, (actual, want)) in result.incipient.iter().zip(expected).enumerate() {
                common::assert_close(
                    *actual,
                    *want,
                    case.tolerance,
                    &format!("{context} (incipient[{index}])"),
                );
            }
        }
        if let Some(expected) = case.vector("k") {
            for (index, (actual, want)) in result.k.iter().zip(expected).enumerate() {
                common::assert_close(
                    *actual,
                    *want,
                    case.tolerance,
                    &format!("{context} (K[{index}])"),
                );
            }
        }
        assert_eq!(
            result.supercritical,
            common::expected(case, "supercritical") != 0.0,
            "{context}: the class's supercritical flag"
        );
        common::assert_consistent(&result, context);
    }
}
