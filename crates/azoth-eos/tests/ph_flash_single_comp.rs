//! Spec-driven tests for the `eos.ph_flash_single_comp` model.

use azoth_core::units::{joules_per_mole, pascals};
use azoth_eos::Cubic;
use azoth_eos::databank;
use azoth_eos::ph_flash_single_comp::ph_flash_single_comp;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.ph_flash_single_comp";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::PhFlashSingleCompResult {
    let cubic = match case.string("eos").unwrap_or("pr") {
        "pr" => Cubic::Pr,
        "srk" => Cubic::Srk,
        other => panic!("case `{}` names an unsupported cubic {other:?}", case.id),
    };
    let (mixture, ideal_gas) =
        databank::mixture_of(case.list("components").expect("components"), cubic, None)
            .unwrap_or_else(|e| panic!("case `{}` should resolve but failed: {e}", case.id));
    ph_flash_single_comp(
        &mixture,
        &ideal_gas,
        pascals(common::input(case, "P")),
        joules_per_mole(common::input(case, "H")),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model");
    assert!(!spec.cases.is_empty(), "the model should have cases");
    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.temperature.value,
            common::expected(case, "temperature"),
            case.tolerance,
            &format!("{context} (temperature)"),
        );
        if let Some(wanted) = case.expected_value("vapour_fraction") {
            common::assert_close(
                result.vapour_fraction.expect("a two-phase answer"),
                wanted,
                case.tolerance,
                &format!("{context} (vapour_fraction)"),
            );
        } else {
            assert!(
                result.vapour_fraction.is_none(),
                "{context}: a single-phase answer has no vapour fraction"
            );
        }
        common::assert_consistent(&result, context);
    }
}

/// The lever rule is linear in the enthalpy, so two inside-span calls predict a third.
#[test]
fn the_split_is_the_fraction_of_the_span_the_enthalpy_is() {
    let (mixture, ideal_gas) =
        databank::mixture_of(&["propane"], Cubic::Pr, None).expect("propane");
    let p = pascals(5.0e5);
    let at = |h: f64| {
        ph_flash_single_comp(&mixture, &ideal_gas, p, joules_per_mole(h))
            .expect("a state inside the two-phase region has a split")
    };
    let (h_a, h_b) = (-10_000.0, -6_000.0);
    let (a, b) = (at(h_a), at(h_b));
    let (beta_a, beta_b) = (
        a.vapour_fraction.expect("two-phase"),
        b.vapour_fraction.expect("two-phase"),
    );
    let mid = 0.5 * (h_a + h_b);
    let predicted = 0.5 * (beta_a + beta_b);
    let result = at(mid);
    assert!((result.vapour_fraction.expect("two-phase") - predicted).abs() < 1e-12);
    assert!((result.temperature.value - a.temperature.value).abs() < 1e-9);
}
