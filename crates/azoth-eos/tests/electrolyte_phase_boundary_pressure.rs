//! Spec-driven tests for the `eos.electrolyte_phase_boundary_pressure` model.

use azoth_core::AzothError;
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::electrolyte_phase_boundary_pressure::{
    BoundaryPhase, electrolyte_phase_boundary_pressure,
};
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.electrolyte_phase_boundary_pressure";

fn target_phase(case: &TestCase) -> BoundaryPhase {
    case.string("target_phase")
        .expect("target_phase")
        .parse()
        .expect("the case's target phase")
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());

    for case in spec.cases {
        let tolerance = common::input(case, "tolerance_pressure");
        let result = electrolyte_phase_boundary_pressure(
            case.list("components").expect("components"),
            case.vector("moles").expect("moles"),
            kelvins(common::input(case, "T")),
            target_phase(case),
            pascals(common::input(case, "lower_pressure")),
            pascals(common::input(case, "upper_pressure")),
            pascals(tolerance),
            common::input(case, "max_iterations") as u32,
        )
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (name, actual) in [
            ("lower_bound", result.lower_bound),
            ("upper_bound", result.upper_bound),
            ("boundary_value", result.boundary_value),
            ("bracket_width", result.bracket_width),
            ("target_present_value", result.target_present_value),
            ("target_phase_fraction", result.target_phase_fraction),
            ("iterations", f64::from(result.iterations)),
            ("flash_evaluations", f64::from(result.flash_evaluations)),
        ] {
            common::assert_close(
                actual,
                common::expected(case, name),
                case.tolerance,
                &format!("{} ({name})", context),
            );
        }
        assert_eq!(
            result.target_present_at_lower_bound,
            common::expected(case, "target_present_at_lower_bound") != 0.0,
            "{context}: target present at the lower bound"
        );
        for name in ["target_phase", "lower_topology", "upper_topology"] {
            let expected = case.expected_string(name).unwrap_or_else(|| {
                panic!(
                    "test `{}` does not supply expected string `{name}`",
                    case.id
                )
            });
            let actual = match name {
                "target_phase" => &result.target_phase,
                "lower_topology" => &result.lower_topology,
                _ => &result.upper_topology,
            };
            assert_eq!(actual, expected, "{context}: {name}");
        }

        assert!(
            result.boundary_value > result.lower_bound
                && result.boundary_value < result.upper_bound,
            "{context}: the answer is inside the bracket"
        );
        assert!(
            result.bracket_width <= tolerance,
            "{context}: the bracket closed to the tolerance"
        );
        assert_ne!(
            result.lower_topology, result.upper_topology,
            "{context}: the bracket's ends are different topologies"
        );
        assert!(
            result.lower_topology.contains(&result.target_phase)
                || result.upper_topology.contains(&result.target_phase),
            "{context}: one end carries the target phase"
        );
        assert!(
            result.target_phase_fraction > 1.0e-10,
            "{context}: the retained endpoint has the target phase"
        );
        assert_eq!(
            result.flash_evaluations,
            result.iterations + 2,
            "{context}: the cold bracket counts its two ends and one flash per step"
        );
        assert!(
            result.max_material_balance_residual <= 1.0e-7,
            "{context}: the material-balance gate"
        );
        assert!(
            result.max_phase_normalization_residual <= 1.0e-10,
            "{context}: the normalization gate"
        );
        assert!(
            result.aqueous_charge_molality.abs() <= 1.0e-8,
            "{context}: the electroneutrality gate"
        );
        assert!(
            result.max_ion_mole_fraction_outside_aqueous <= 1.0e-30,
            "{context}: the ion-confinement gate"
        );
        assert!(
            result.max_log_fugacity_residual <= 1.0e-5,
            "{context}: the fugacity-closure gate"
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_class_refuses_an_unbracketed_or_reversed_bracket() {
    let components = ["methane", "n-heptane", "water", "Na+", "Cl-"];
    let moles = [5.0, 2.0, 55.508, 1.0, 1.0];
    let run = |lower_bara: f64, upper_bara: f64| {
        electrolyte_phase_boundary_pressure(
            &components,
            &moles,
            kelvins(313.15),
            BoundaryPhase::Gas,
            pascals(lower_bara * 1.0e5),
            pascals(upper_bara * 1.0e5),
            pascals(25_000.0),
            20,
        )
    };

    // Both bounds above the 386.035 bara boundary: the gas is absent at both ends.
    let unbracketed = run(390.0, 395.0);
    assert!(
        matches!(unbracketed, Err(AzothError::InvalidInput { .. })),
        "an unbracketed pair must refuse, got {unbracketed:?}"
    );
    // The class's constructor refuses bounds that are not ordered.
    let reversed = run(400.0, 200.0);
    assert!(
        matches!(reversed, Err(AzothError::InvalidInput { .. })),
        "a reversed bracket must refuse, got {reversed:?}"
    );
}
