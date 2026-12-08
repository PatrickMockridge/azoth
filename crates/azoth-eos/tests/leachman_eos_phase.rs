//! Spec-driven tests for the `eos.leachman_eos_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{hydrogen_phase, leachman_eos_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.leachman_eos_phase";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = leachman_eos_phase(
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            common::input_str(case, "hydrogen_type"),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("molar_volume", result.molar_volume.value),
            ("ln_phi", result.ln_phi),
            ("u", result.u.value),
            ("h", result.h.value),
            ("s", result.s.value),
            ("cv", result.cv.value),
            ("cp", result.cp.value),
            ("g", result.g.value),
            ("w", result.w.value),
            ("kappa", result.kappa),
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
        common::assert_consistent(&result, context);
    }
}

/// **The gas root is the equation model's state.** The surface's line-for-line
/// `DensityLeachman(0)` and `eos.hydrogen_phase`'s Newton reach the same root at these
/// dilute states, so every shared caloric output agrees.
#[test]
fn the_gas_root_is_the_equation_models_state() {
    for (t, p, hydrogen_type) in [
        (300.0, 1.0e6, "normal"),
        (300.0, 1.0e6, "para"),
        (300.0, 1.0e6, "ortho"),
        (298.15, 1.0e6, "normal"),
    ] {
        let equation =
            hydrogen_phase(kelvins(t), pascals(p), hydrogen_type, "vapour").expect("the equation");
        let surface = leachman_eos_phase(kelvins(t), pascals(p), hydrogen_type, "vapour")
            .expect("the surface");
        common::assert_close(equation.z_factor, surface.z_factor, 1.0e-10, "z_factor");
        common::assert_close(equation.u.value, surface.u.value, 1.0e-10, "u");
        common::assert_close(equation.h.value, surface.h.value, 1.0e-10, "h");
        common::assert_close(equation.s.value, surface.s.value, 1.0e-10, "s");
        common::assert_close(equation.cv.value, surface.cv.value, 1.0e-10, "cv");
        common::assert_close(equation.cp.value, surface.cp.value, 1.0e-10, "cp");
        common::assert_close(equation.g.value, surface.g.value, 1.0e-10, "g");
    }
}

/// **The liquid root is the dense one.** At 14.4 K and 18.8 bar para-hydrogen has both
/// roots; the liquid request is the mechanically stable dense branch, at a much smaller
/// molar volume and compressibility.
#[test]
fn the_liquid_root_is_the_dense_one() {
    let vapour = leachman_eos_phase(kelvins(14.4), pascals(1.88e6), "para", "vapour")
        .expect("the vapour root");
    let liquid = leachman_eos_phase(kelvins(14.4), pascals(1.88e6), "para", "liquid")
        .expect("the liquid root");
    assert!(liquid.molar_volume.value * 2.0 < vapour.molar_volume.value);
    assert!(liquid.z_factor < vapour.z_factor);
}

/// A liquid request at or above the critical temperature silently takes the single root,
/// as `getMolarDensity` does.
#[test]
fn a_liquid_request_above_the_critical_temperature_takes_the_single_root() {
    let vapour = leachman_eos_phase(kelvins(400.0), pascals(1.0e7), "normal", "vapour")
        .expect("the vapour root");
    let liquid = leachman_eos_phase(kelvins(400.0), pascals(1.0e7), "normal", "liquid")
        .expect("the single root");
    assert_eq!(vapour.z_factor, liquid.z_factor);
    assert_eq!(vapour.molar_volume.value, liquid.molar_volume.value);
    assert_eq!(vapour.ln_phi, liquid.ln_phi);
}

/// Unknown enums and non-positive states are refused; a liquid request with no stable
/// dense crossing is a solver refusal, not a metastable gas root.
#[test]
fn the_refusals() {
    use azoth_core::AzothError;

    for error in [
        leachman_eos_phase(kelvins(300.0), pascals(1.0e6), "unobtainium", "vapour")
            .expect_err("not an isomer"),
        leachman_eos_phase(kelvins(300.0), pascals(1.0e6), "normal", "supercritical")
            .expect_err("not a density root"),
    ] {
        assert!(
            matches!(error, AzothError::InvalidInput { .. }),
            "{error:?}"
        );
    }

    for error in [
        leachman_eos_phase(kelvins(0.0), pascals(1.0e6), "normal", "vapour")
            .expect_err("zero kelvin"),
        leachman_eos_phase(kelvins(300.0), pascals(0.0), "normal", "vapour")
            .expect_err("zero pressure"),
    ] {
        assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
    }

    let error = leachman_eos_phase(kelvins(20.0), pascals(1.0e14), "para", "liquid")
        .expect_err("no mechanically stable dense root");
    assert!(
        matches!(error, AzothError::SolverNotConverged { .. }),
        "{error:?}"
    );
}
