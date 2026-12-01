//! Spec-driven tests for the `eos.csp_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::csp_phase::csp_phase;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.csp_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::CspPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    csp_phase(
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
        for (name, got) in [
            ("ln_phi", &result.ln_phi),
            ("component_f_scale", &result.component_f_scale),
            ("component_h_scale", &result.component_h_scale),
        ] {
            let expected = case.expected_vector(name).expect(name);
            for (i, (&got, &want)) in got.iter().zip(expected).enumerate() {
                common::assert_close(
                    got,
                    want,
                    case.tolerance,
                    &format!("{context} ({name}[{i}])"),
                );
            }
        }
        for (name, got) in [
            ("h_res", result.h_res.value),
            ("s_res", result.s_res.value),
            ("cp_res", result.cp_res.value),
            ("molar_volume", result.molar_volume.value),
            ("residual_helmholtz", result.residual_helmholtz),
            ("f_scale", result.f_scale),
            ("h_scale", result.h_scale),
            ("reference_temperature", result.reference_temperature.value),
            ("reference_pressure", result.reference_pressure.value),
            (
                "reference_molar_volume",
                result.reference_molar_volume.value,
            ),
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

/// NeqSim's `methaneMapsOntoItself`: the pure-fluid map is the identity.
#[test]
fn pure_methane_maps_onto_itself() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model is in its table");
    let case = spec
        .cases
        .iter()
        .find(|case| case.id == "pure_methane_maps_onto_itself")
        .expect("the identity case is in the spec");
    let result = call(case);
    common::assert_close(result.f_scale, 1.0, 1e-12, "f_scale");
    common::assert_close(result.h_scale, 1.0, 1e-12, "h_scale");
    common::assert_close(result.reference_temperature.value, 240.0, 1e-9, "T_ref");
    common::assert_close(
        result.reference_molar_volume.value,
        result.molar_volume.value,
        1e-12,
        "V_ref",
    );
}
