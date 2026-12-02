//! Spec-driven tests for the `eos.pt_phase_envelope_grid` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::Cubic;
use azoth_eos::mixture::Mixture;
use azoth_eos::{databank, model_gen, pt_phase_envelope_grid};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.pt_phase_envelope_grid";

fn mixture_of(case: &TestCase) -> Mixture {
    let cubic = match case.string("eos").unwrap_or("pr") {
        "pr" => Cubic::Pr,
        "srk" => Cubic::Srk,
        other => panic!("case `{}` names an unsupported cubic {other:?}", case.id),
    };
    databank::mixture_of(case.list("components").expect("components"), cubic, None)
        .expect("the case's components resolve")
        .0
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());

    for case in spec.cases {
        let mixture = mixture_of(case);
        let result = pt_phase_envelope_grid(
            &mixture,
            case.vector("z").expect("z"),
            pascals(common::input(case, "min_pressure")),
            pascals(common::input(case, "max_pressure")),
            kelvins(common::input(case, "min_temperature")),
            kelvins(common::input(case, "max_temperature")),
            pascals(common::input(case, "pressure_step")),
            kelvins(common::input(case, "temperature_step")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.cricondenbar_pressure.value,
            common::expected(case, "cricondenbar_pressure"),
            case.tolerance,
            &format!("{context} (cricondenbar)"),
        );
        common::assert_close(
            result.cricondentherm_temperature.value,
            common::expected(case, "cricondentherm_temperature"),
            case.tolerance,
            &format!("{context} (cricondentherm)"),
        );
        assert!(
            !result.boundary_pressure.is_empty(),
            "{context}: the grid should find transitions"
        );
        assert_eq!(
            result.boundary_pressure.len(),
            result.boundary_temperature.len(),
            "{context}: the boundary vectors are parallel"
        );
        assert_eq!(
            result.boundary_pressure.len(),
            result.boundary_vapour_fraction.len(),
            "{context}: the boundary vectors are parallel"
        );
        assert!(
            result.flash_evaluations > 0,
            "{context}: the grid evaluates flashes"
        );
        common::assert_consistent(&result, context);
    }
}
