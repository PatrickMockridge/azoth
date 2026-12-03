//! Spec-driven tests for the three wax solid-solution models.
//!
//! Every expected value is a row of `validation/neqsim/captures/wax_row_probe.tsv`.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::mixture::Mixture;
use azoth_eos::{
    Cubic, coutinho_wax_fugacity, databank, model_gen, wilson_wax_fugacity, won_wax_fugacity,
};
use azoth_test_support as common;

fn mixture_from_case(case: &TestCase) -> Mixture {
    let names = case.list("components").expect("components");
    databank::mixture_of(names, Cubic::Srk, None)
        .expect("the case's components resolve")
        .0
}

fn assert_vectors(got: &[f64], want: &[f64], tolerance: f64, context: &str) {
    assert_eq!(got.len(), want.len(), "{context}: the vector length");
    for (index, (got, want)) in got.iter().zip(want).enumerate() {
        common::assert_close(*got, *want, tolerance, &format!("{context}[{index}]"));
    }
}

fn inputs(case: &TestCase) -> (f64, f64, &[f64]) {
    (
        common::input(case, "T"),
        common::input(case, "P"),
        case.vector("x").expect("x"),
    )
}

#[test]
fn the_won_model_reproduces_its_capture() {
    let spec = model_gen::model("eos.won_wax_fugacity").expect("the model is in its table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mixture = mixture_from_case(case);
        let (t, p, x) = inputs(case);
        let result = won_wax_fugacity(&mixture, kelvins(t), pascals(p), x).expect("computes");
        let context = format!("{}::{}", spec.id, case.id);
        assert_vectors(
            &result.fugacity_coefficient,
            case.expected_vector("fugacity_coefficient")
                .expect("the case states the coefficients"),
            case.tolerance,
            &format!("{context}::fugacity_coefficient"),
        );
        assert_vectors(
            &result.activity_coefficient,
            case.expected_vector("activity_coefficient")
                .expect("the case states the activities"),
            case.tolerance,
            &format!("{context}::activity_coefficient"),
        );
        common::assert_consistent(&result, &context);
    }
}

#[test]
fn the_wilson_model_reproduces_its_capture() {
    let spec = model_gen::model("eos.wilson_wax_fugacity").expect("the model is in its table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mixture = mixture_from_case(case);
        let (t, p, x) = inputs(case);
        let result = wilson_wax_fugacity(&mixture, kelvins(t), pascals(p), x).expect("computes");
        let context = format!("{}::{}", spec.id, case.id);
        assert_vectors(
            &result.fugacity_coefficient,
            case.expected_vector("fugacity_coefficient")
                .expect("the case states the coefficients"),
            case.tolerance,
            &format!("{context}::fugacity_coefficient"),
        );
        assert_vectors(
            &result.activity_coefficient,
            case.expected_vector("activity_coefficient")
                .expect("the case states the activities"),
            case.tolerance,
            &format!("{context}::activity_coefficient"),
        );
        common::assert_consistent(&result, &context);
    }
}

#[test]
fn the_coutinho_model_reproduces_its_capture() {
    let spec = model_gen::model("eos.coutinho_wax_fugacity").expect("the model is in its table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mixture = mixture_from_case(case);
        let (t, p, x) = inputs(case);
        let result = coutinho_wax_fugacity(&mixture, kelvins(t), pascals(p), x).expect("computes");
        let context = format!("{}::{}", spec.id, case.id);
        assert_vectors(
            &result.fugacity_coefficient,
            case.expected_vector("fugacity_coefficient")
                .expect("the case states the coefficients"),
            case.tolerance,
            &format!("{context}::fugacity_coefficient"),
        );
        assert_vectors(
            &result.activity_coefficient,
            case.expected_vector("activity_coefficient")
                .expect("the case states the activities"),
            case.tolerance,
            &format!("{context}::activity_coefficient"),
        );
        common::assert_consistent(&result, &context);
    }
}
