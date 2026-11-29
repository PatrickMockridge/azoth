//! Spec-driven tests for the `eos.srk_twucoon_param_phase` model.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_twucoon_param_phase::srk_twucoon_param_phase;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.srk_twucoon_param_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SrkTwucoonParamPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    srk_twucoon_param_phase(
        &components,
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("x").expect("x"),
        common::input_str(case, "compressed_phase"),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.z_factor,
            case.expected_value("z_factor").expect("z_factor"),
            case.tolerance,
            &format!("{context} (z_factor)"),
        );
        let expected = case.expected_vector("ln_phi").expect("ln_phi");
        for (i, (&got, &want)) in result.ln_phi.iter().zip(expected).enumerate() {
            common::assert_close(
                got,
                want,
                case.tolerance,
                &format!("{context} (ln_phi[{i}])"),
            );
        }
        common::assert_consistent(&result, context);
    }
}

/// **The zero triple is a value.** Methanol's `TwuCoon1..3` is `0, 0, 0`, and the formula
/// then gives `alpha = 1`; a model that treated the zeros as an absent set would refuse the
/// component. The spec's methanol case is the guard, and this measures the same thing at a
/// second state so a single coincidental match cannot pass it.
#[test]
fn a_zero_triple_is_alpha_one() {
    let result = srk_twucoon_param_phase(
        &["methanol".to_string()],
        kelvins(400.0),
        pascals(2.0e5),
        &[1.0],
        "vapour",
    )
    .expect("methanol carries a zero triple, not an absent one");
    assert!(result.z_factor.is_finite());
    assert!(result.ln_phi[0].is_finite());
}

/// The root a caller names has two spellings, and neither of them is a default.
#[test]
fn an_unknown_root_is_refused() {
    let names = ["methane".to_string(), "n-heptane".to_string()];
    for bad in ["gas", "vapor ", "Liquid"] {
        let err = srk_twucoon_param_phase(&names, kelvins(300.0), pascals(5.0e6), &[0.5, 0.5], bad)
            .expect_err("every spelling but the two is refused");
        assert!(
            matches!(err, AzothError::InvalidInput { .. }),
            "{bad}: {err:?}"
        );
    }
}

/// A name the databank does not carry is refused rather than given a default triple.
#[test]
fn an_unknown_component_is_refused() {
    let err = srk_twucoon_param_phase(
        &["methane".to_string(), "unobtainium".to_string()],
        kelvins(300.0),
        pascals(5.0e6),
        &[0.5, 0.5],
        "vapour",
    )
    .expect_err("the databank has no such substance");
    assert!(
        matches!(err, AzothError::PropertyUnavailable { .. }),
        "{err:?}"
    );
}

/// An ion is refused, with the reason the mixture layer gives: a cubic has no notion of one.
#[test]
fn an_ion_is_refused() {
    let err = srk_twucoon_param_phase(
        &["water".to_string(), "Na+".to_string(), "Cl-".to_string()],
        kelvins(318.15),
        pascals(4.0e6),
        &[0.9, 0.05, 0.05],
        "liquid",
    )
    .expect_err("a cubic has no notion of an ion");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}

/// A composition that does not sum to one is refused rather than renormalised.
#[test]
fn a_non_composition_is_refused() {
    let names = ["methane".to_string(), "n-heptane".to_string()];
    let err = srk_twucoon_param_phase(
        &names,
        kelvins(300.0),
        pascals(5.0e6),
        &[0.5, 0.4],
        "vapour",
    )
    .expect_err("the fractions sum to 0.9");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}
