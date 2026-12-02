//! Spec-driven tests for the `eos.ionic_aqueous_phase_equilibrium` model.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::ionic_aqueous_phase_equilibrium::ionic_aqueous_phase_equilibrium;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.ionic_aqueous_phase_equilibrium";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::IonicAqueousPhaseEquilibriumResult {
    let components: Vec<String> = case
        .list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    ionic_aqueous_phase_equilibrium(
        &components,
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("moles").expect("moles"),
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
            f64::from(result.phase_count),
            case.expected_value("phase_count").expect("phase_count"),
            case.tolerance,
            &format!("{context} (phase_count)"),
        );
        if let Some(wanted) = case.expected_string("accepted_root") {
            assert_eq!(
                result.accepted_root, wanted,
                "{context}: the root the first phase was solved on"
            );
        }
        for (i, (got, want)) in result
            .phase_fractions
            .iter()
            .zip(
                case.expected_vector("phase_fractions")
                    .expect("phase_fractions"),
            )
            .enumerate()
        {
            common::assert_close(
                *got,
                *want,
                case.tolerance,
                &format!("{context} (phase_fractions[{i}])"),
            );
        }
        common::assert_close(
            result.minimum_trial_distance,
            case.expected_value("minimum_trial_distance")
                .expect("minimum_trial_distance"),
            case.tolerance,
            &format!("{context} (minimum_trial_distance)"),
        );
        let components = case.list("components").expect("components").len();
        assert_eq!(
            result.x.len(),
            result.phase_count as usize,
            "{context}: one composition row per phase"
        );
        for row in &result.x {
            assert_eq!(
                row.len(),
                components,
                "{context}: one composition entry per component"
            );
        }
        common::assert_consistent(&result, context);
    }
}

/// **A feed outside the general ionic scope is refused rather than answered.**
///
/// `isIonicAqueousRootSearchApplicable` asks for water, ions and at least one molecular
/// solute, with the water in excess. The three refusals below are the ways that is missed.
#[test]
fn a_feed_outside_the_scope_is_refused() {
    let feed = |names: &[&str], moles: &[f64]| {
        let components: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
        ionic_aqueous_phase_equilibrium(&components, kelvins(283.15), pascals(1.0e7), moles)
    };

    // No ion: a molecular solution is a different model.
    let error = feed(&["methane", "water"], &[1.0, 10.0]).expect_err("there is no ion");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
    assert_eq!(error.field(), Some("components"));

    // Water and ions alone: there is no molecular solute to split.
    let error = feed(&["water", "Na+", "Cl-"], &[10.0, 0.01, 0.01])
        .expect_err("there is no molecular solute");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    // A molecular solute in excess of the water: a gas with a little water, not a brine.
    let error = feed(
        &["methane", "water", "Na+", "Cl-"],
        &[10.0, 1.0, 0.01, 0.01],
    )
    .expect_err("water must be in excess");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}
