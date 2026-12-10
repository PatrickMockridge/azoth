//! Spec-driven tests for the `eos.gerg_water_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{gerg_water_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.gerg_water_phase";

fn names(case: &azoth_core::spec::TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = gerg_water_phase(
            &names(case),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            case.vector("x").expect("x"),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("h_res", result.h_res.value),
            ("s_res", result.s_res.value),
            ("cp_res", result.cp_res.value),
            ("molar_volume", result.molar_volume.value),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual,
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        if let Some(want) = case.expected_vector("ln_phi") {
            assert_eq!(result.ln_phi.len(), want.len(), "{context}: ln_phi length");
            for (index, (actual, expected)) in result.ln_phi.iter().zip(want).enumerate() {
                common::assert_close(
                    *actual,
                    *expected,
                    case.tolerance,
                    &format!("{context} (ln_phi[{index}])"),
                );
            }
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_water_alpha_matches_its_own_calc() {
    // `eos.gerg_water_alpha`'s worked example: alpha(300 K, Tc = 647.3 K) is
    // 1.6127672229530905 with the liquid set.
    let alpha = azoth_eos::alpha_term::AlphaTerm::alpha(
        &azoth_eos::alpha_term::GergWater {
            critical_temperature: 647.3,
        },
        300.0 / 647.3,
    );
    common::assert_close(alpha, 1.6127672229530905, 1.0e-12, "water alpha at 300 K");
}

#[test]
fn the_refusals() {
    let water = vec!["water".to_string()];
    let errors = [
        gerg_water_phase(&water, kelvins(0.0), pascals(1.0e5), &[1.0], "liquid")
            .expect_err("zero temperature"),
        gerg_water_phase(&water, kelvins(300.0), pascals(0.0), &[1.0], "liquid")
            .expect_err("zero pressure"),
        gerg_water_phase(
            &water,
            kelvins(300.0),
            pascals(1.0e5),
            &[1.0],
            "supercritical",
        )
        .expect_err("unknown root"),
        gerg_water_phase(&water, kelvins(300.0), pascals(1.0e5), &[0.5], "liquid")
            .expect_err("composition does not sum to one"),
    ];
    for error in errors {
        assert!(
            matches!(
                error,
                azoth_core::AzothError::OutOfRange { .. }
                    | azoth_core::AzothError::InvalidInput { .. }
            ),
            "unexpected error {error:?}"
        );
    }
}
