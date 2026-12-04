//! Spec-driven tests for the `eos.vh_flash_qfunc` model.

use azoth_core::units::{cubic_meters_per_mole, joules_per_mole};
use azoth_eos::Cubic;
use azoth_eos::databank;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.vh_flash_qfunc";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::VhFlashQfuncResult {
    let cubic = match case.string("eos").unwrap_or("pr") {
        "srk" => Cubic::Srk,
        _ => Cubic::Pr,
    };
    let (mixture, ideal_gas) =
        databank::mixture_of(case.list("components").expect("components"), cubic, None)
            .unwrap_or_else(|e| panic!("case `{}` should resolve but failed: {e}", case.id));
    azoth_eos::vh_flash_qfunc::vh_flash_qfunc(
        &mixture,
        &ideal_gas,
        cubic_meters_per_mole(common::input(case, "V")),
        joules_per_mole(common::input(case, "H")),
        case.vector("z").expect("z"),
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
        for name in ["P", "T"] {
            let got = if name == "P" {
                result.pressure.value
            } else {
                result.temperature.value
            };
            common::assert_close(
                got,
                common::expected(case, name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn every_case_closes_both_specifications() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model");
    for case in spec.cases {
        let result = call(case);
        let at = format!("{}::{}", spec.id, case.id);
        assert!(
            result.residual_v <= 1.0e-8,
            "{at}: volume residual {}",
            result.residual_v
        );
        assert!(
            result.residual_h <= 1.0e-8,
            "{at}: enthalpy residual {}",
            result.residual_h
        );
    }
}

#[test]
fn a_non_positive_volume_is_refused() {
    let (mixture, ideal_gas) =
        databank::mixture_of(&["methane", "n-butane"], Cubic::Pr, None).expect("both resolve");
    let error = azoth_eos::vh_flash_qfunc::vh_flash_qfunc(
        &mixture,
        &ideal_gas,
        cubic_meters_per_mole(0.0),
        joules_per_mole(-367.87),
        &[0.6, 0.4],
    )
    .expect_err("a zero molar volume is refused");
    assert!(
        matches!(error, azoth_core::AzothError::OutOfRange { .. }),
        "{error:?}"
    );
}
