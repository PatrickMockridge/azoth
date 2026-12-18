//! Spec-driven tests for the `eos.classic_t_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::classic_t_phase::classic_t_phase;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.classic_t_phase";

fn components(case: &azoth_core::spec::TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ClassicTPhaseResult {
    classic_t_phase(
        &components(case),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("x").expect("x"),
        common::input_str(case, "cubic"),
        common::input_str(case, "form"),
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
        for (name, got) in [
            ("h_res", result.h_res.value),
            ("s_res", result.s_res.value),
            ("cp_res", result.cp_res.value),
            ("molar_volume", result.molar_volume.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        common::assert_consistent(&result, context);
    }
}

/// The two zero-slope fluids: with `KIJTSRK`/`KIJTPR` zero, the classic-T matrix is the
/// constant matrix and the state must equal the plain SRK/PR state at the same root.
#[test]
fn a_zero_slope_fluid_matches_the_classic_phase() {
    let names = vec!["methane".to_string(), "ethane".to_string()];
    let x = [0.7, 0.3];
    let t = kelvins(300.0);
    let p = pascals(5.0e6);

    for form in ["relative_temperature", "inverse_temperature"] {
        let srk = classic_t_phase(&names, t, p, &x, "srk", form, "vapour").expect("srk");
        let plain_srk = azoth_eos::srk_phase(&names, t, p, &x, "vapour").expect("plain srk");
        common::assert_close(srk.z_factor, plain_srk.z_factor, 1.0e-12, "srk z");
        for (got, want) in srk.ln_phi.iter().zip(&plain_srk.ln_phi) {
            common::assert_close(*got, *want, 1.0e-12, "srk ln_phi");
        }
        common::assert_close(srk.h_res.value, plain_srk.h_res.value, 1.0e-9, "srk h");
        common::assert_close(srk.s_res.value, plain_srk.s_res.value, 1.0e-9, "srk s");
        common::assert_close(srk.cp_res.value, plain_srk.cp_res.value, 1.0e-9, "srk cp");

        let pr = classic_t_phase(&names, t, p, &x, "pr", form, "vapour").expect("pr");
        let plain_pr =
            azoth_eos::pr_lee_kesler_phase(&names, t, p, &x, "vapour").expect("plain pr");
        common::assert_close(pr.z_factor, plain_pr.z_factor, 1.0e-12, "pr z");
        common::assert_close(pr.h_res.value, plain_pr.h_res.value, 1.0e-9, "pr h");
        common::assert_close(pr.s_res.value, plain_pr.s_res.value, 1.0e-9, "pr s");
    }
}

/// The release's own table: a non-zero slope changes the state, and the two forms differ.
#[test]
fn the_two_forms_differ_where_the_slope_is_nonzero() {
    let names = vec!["water".to_string(), "methane".to_string()];
    let x = [0.1, 0.9];
    let t = kelvins(350.0);
    let p = pascals(5.0e6);
    let relative =
        classic_t_phase(&names, t, p, &x, "pr", "relative_temperature", "vapour").expect("rel");
    let inverse =
        classic_t_phase(&names, t, p, &x, "pr", "inverse_temperature", "vapour").expect("inv");
    let plain = azoth_eos::pr_lee_kesler_phase(&names, t, p, &x, "vapour").expect("plain");
    assert!((relative.z_factor - inverse.z_factor).abs() > 1.0e-3);
    assert!((relative.z_factor - plain.z_factor).abs() > 1.0e-3);
}

#[test]
fn unknown_cubic_and_form_are_refused() {
    let names = vec!["methane".to_string(), "ethane".to_string()];
    let t = kelvins(300.0);
    let p = pascals(5.0e6);
    assert!(
        classic_t_phase(
            &names,
            t,
            p,
            &[0.7, 0.3],
            "rk",
            "relative_temperature",
            "vapour"
        )
        .is_err()
    );
    assert!(classic_t_phase(&names, t, p, &[0.7, 0.3], "srk", "plain", "vapour").is_err());
}
