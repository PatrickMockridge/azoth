//! Spec-driven tests for the `eos.srk_peneloux_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_peneloux_phase::srk_peneloux_phase;
use azoth_eos::{Cubic, MOLAR_GAS_CONSTANT, RootSide};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.srk_peneloux_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SrkPenelouxPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    srk_peneloux_phase(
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

/// The class's shift is inside `b`, before the root is solved; applying the same
/// covolume correction to plain SRK's reduced pair must reproduce the model.
#[test]
fn the_shift_is_inside_b() {
    let names = ["methane", "n-butane"];
    let x = [0.7, 0.3];
    let t = kelvins(300.0);
    let p = pascals(5.0e6);
    let components: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();

    let shifted = srk_peneloux_phase(&components, t, p, &x, "vapour").expect("the model computes");
    let (plain_mixture, _) =
        azoth_eos::databank::mixture_of(&names, Cubic::Srk, None).expect("the databank resolves");
    let mut reduced = plain_mixture
        .reduced_parameters(t, p)
        .expect("the reduced parameters compute");
    let plain = plain_mixture
        .phase_state(&reduced, &x, RootSide::Vapour)
        .expect("plain SRK computes");
    for (index, component) in plain_mixture.components().iter().enumerate() {
        reduced.b[index] -= component.volume_shift_srk * p.value / (MOLAR_GAS_CONSTANT * t.value);
    }
    let expected = plain_mixture
        .phase_state(&reduced, &x, RootSide::Vapour)
        .expect("the shifted SRK computes");

    common::assert_close(
        shifted.z_factor,
        expected.z,
        1.0e-12,
        "the model's Z and the shifted-b SRK Z",
    );
    common::assert_close(
        shifted.molar_volume.value,
        shifted.z_factor * azoth_eos::association::R * t.value / p.value,
        1.0e-12,
        "the model's molar volume and Z R T / P",
    );
    assert!(
        (shifted.z_factor - plain.z).abs() > 1.0e-6,
        "the translation must move Z off plain SRK"
    );
}
