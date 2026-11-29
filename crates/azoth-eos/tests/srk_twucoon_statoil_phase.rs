//! Spec-driven tests for the `eos.srk_twucoon_statoil_phase` model.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_twucoon_statoil_phase::srk_twucoon_statoil_phase;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.srk_twucoon_statoil_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SrkTwucoonStatoilPhaseResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    srk_twucoon_statoil_phase(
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
        common::assert_consistent(&result, context);
    }
}

/// **The Statoil term is mercury-only.** The spec's mercury-free cases carry the plain
/// `SystemSrkEos` reference's numbers; this test calls the same state through both the
/// Statoil model and a hand-built SRK mixture and holds them together, so the identity is
/// asserted rather than trusted to a copied literal.
#[test]
fn a_mercury_free_fluid_is_plain_srk() {
    use azoth_eos::databank::{mixture_of, srk_twucoon_statoil_mixture_of};
    use azoth_eos::{Alpha, Cubic};

    let names = ["methane", "CO2", "n-heptane"];
    let x = [0.864544323556013, 0.131249974394123, 0.00420570204986387];

    let (srk, _) = mixture_of(&names, Cubic::Srk, None).expect("the SRK mixture");
    let (statoil, _) = srk_twucoon_statoil_mixture_of(&names, None).expect("the Statoil mixture");
    assert_eq!(statoil.alpha(), Alpha::TwuCoonStatoil);

    let t = kelvins(300.0);
    let p = pascals(5.0e6);
    let srk_reduced = srk.reduced_parameters(t, p).expect("SRK reduction");
    let statoil_reduced = statoil.reduced_parameters(t, p).expect("Statoil reduction");
    for i in 0..names.len() {
        assert_eq!(srk_reduced.a[i], statoil_reduced.a[i], "a[{i}]");
        assert_eq!(srk_reduced.psi[i], statoil_reduced.psi[i], "psi[{i}]");
        assert_eq!(srk_reduced.psi_t[i], statoil_reduced.psi_t[i], "psi_t[{i}]");
    }

    let srk_state = srk
        .phase_state(&srk_reduced, &x, azoth_eos::RootSide::Vapour)
        .expect("the SRK state");
    let statoil_state = statoil
        .phase_state(&statoil_reduced, &x, azoth_eos::RootSide::Vapour)
        .expect("the Statoil state");
    assert_eq!(srk_state.z, statoil_state.z);
    assert_eq!(srk_state.ln_phi, statoil_state.ln_phi);
}

/// The mercury case is not SRK: at least one reduced parameter moves when mercury's triple
/// is attached. A model that ignored the name would pass the mercury-free case and fail
/// this one.
#[test]
fn mercury_takes_the_twu_coon_term() {
    use azoth_eos::Cubic;
    use azoth_eos::databank::{mixture_of, srk_twucoon_statoil_mixture_of};

    let names = ["mercury", "methane", "n-heptane"];
    let (srk, _) = mixture_of(&names, Cubic::Srk, None).expect("the SRK mixture");
    let (statoil, _) = srk_twucoon_statoil_mixture_of(&names, None).expect("the Statoil mixture");
    let t = kelvins(300.0);
    let p = pascals(5.0e6);
    let srk_reduced = srk.reduced_parameters(t, p).expect("SRK reduction");
    let statoil_reduced = statoil.reduced_parameters(t, p).expect("Statoil reduction");

    assert!(
        (srk_reduced.a[0] - statoil_reduced.a[0]).abs() > 1.0e-6,
        "mercury's attraction must move: {} against {}",
        srk_reduced.a[0],
        statoil_reduced.a[0]
    );
    for i in 1..names.len() {
        assert_eq!(srk_reduced.a[i], statoil_reduced.a[i], "a[{i}]");
    }
}

/// The root a caller names has two spellings, and neither of them is a default.
#[test]
fn an_unknown_root_is_refused() {
    let names = ["methane".to_string(), "n-heptane".to_string()];
    for bad in ["gas", "vapor ", "Liquid"] {
        let err =
            srk_twucoon_statoil_phase(&names, kelvins(300.0), pascals(5.0e6), &[0.5, 0.5], bad)
                .expect_err("every spelling but the two is refused");
        assert!(
            matches!(err, AzothError::InvalidInput { .. }),
            "{bad}: {err:?}"
        );
    }
}

/// An ion is refused, with the reason the mixture layer gives.
#[test]
fn an_ion_is_refused() {
    let err = srk_twucoon_statoil_phase(
        &["water".to_string(), "Na+".to_string(), "Cl-".to_string()],
        kelvins(318.15),
        pascals(4.0e6),
        &[0.9, 0.05, 0.05],
        "liquid",
    )
    .expect_err("a cubic has no notion of an ion");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}
