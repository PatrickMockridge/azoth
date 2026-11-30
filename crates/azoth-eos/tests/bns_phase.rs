//! Spec-driven tests for the `eos.bns_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::association::R as NEQSIM_R;
use azoth_eos::bns_phase::bns_phase;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.bns_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::BnsPhaseResult {
    bns_phase(
        case.vector("tc").expect("tc"),
        case.vector("pc").expect("pc"),
        case.vector("acentric_factor").expect("acentric_factor"),
        case.vector("omega_a").expect("omega_a"),
        case.vector("omega_b").expect("omega_b"),
        case.vector("volume_shift").expect("volume_shift"),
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
            ("molar_volume", result.molar_volume.value),
            ("translation", result.translation.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        // The translation is the composition-weighted vshift_i * b_i, with
        // b_i = omega_b_i R Tc_i / Pc_i; it does not depend on the state.
        let x = case.vector("x").expect("x");
        let tc = case.vector("tc").expect("tc");
        let pc = case.vector("pc").expect("pc");
        let omega_b = case.vector("omega_b").expect("omega_b");
        let volume_shift = case.vector("volume_shift").expect("volume_shift");
        let expected_translation: f64 = (0..x.len())
            .map(|i| x[i] * volume_shift[i] * omega_b[i] * NEQSIM_R * tc[i] / pc[i])
            .sum();
        common::assert_close(
            result.translation.value,
            expected_translation,
            1.0e-12,
            &format!("{context} (translation is sum x vshift b)"),
        );
        common::assert_consistent(&result, context);
    }
}
