//! Spec-driven tests for the `eos.wax_appearance_temperature` model.
//!
//! Every expected value is a row of `validation/neqsim/captures/wax_row_probe.tsv`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::mixture::Mixture;
use azoth_eos::{Cubic, databank, model_gen, wax_appearance_temperature};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.wax_appearance_temperature";

fn mixture_from_case(case: &azoth_core::spec::TestCase) -> Mixture {
    let names = case.list("components").expect("components");
    databank::mixture_of(names, Cubic::Srk, None)
        .expect("the case's components resolve")
        .0
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mixture = mixture_from_case(case);
        let result = wax_appearance_temperature(
            &mixture,
            kelvins(common::input(case, "T_start")),
            pascals(common::input(case, "P")),
            case.vector("z").expect("z"),
            case.string("wax_model").unwrap_or("pedersen"),
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));
        let context = format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.wax_temperature.value,
            common::expected(case, "wax_temperature"),
            case.tolerance,
            &format!("{context}::wax_temperature"),
        );
        common::assert_close(
            result.bracket_lower.value,
            common::expected(case, "bracket_lower"),
            case.tolerance,
            &format!("{context}::bracket_lower"),
        );
        common::assert_close(
            result.bracket_upper.value,
            common::expected(case, "bracket_upper"),
            case.tolerance,
            &format!("{context}::bracket_upper"),
        );
        assert_eq!(
            f64::from(result.flash_evaluations),
            common::expected(case, "flash_evaluations"),
            "{context}: the flash count"
        );
        common::assert_consistent(&result, &context);
    }
}
