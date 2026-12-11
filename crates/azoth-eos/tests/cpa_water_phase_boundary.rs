//! Spec-driven tests for the `eos.cpa_water_phase_boundary` model.

use azoth_core::AzothError;
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{cpa_water_phase_boundary, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.cpa_water_phase_boundary";

fn names(case: &TestCase) -> Vec<String> {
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
        let result = cpa_water_phase_boundary(
            &names(case),
            case.vector("z").expect("z"),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        assert_eq!(
            result.boundaries.len(),
            3,
            "{context}: the three boundaries"
        );
        for (row, boundary) in result
            .boundaries
            .iter()
            .zip(["liquid_water", "ice", "hydrate"])
        {
            assert_eq!(row.boundary, boundary, "{context}: the row order");
            if row.status == "converged" {
                assert!(
                    row.temperature.is_some()
                        && row.residual.is_some()
                        && row.water_activity.is_some(),
                    "{context}: a converged boundary carries its numbers"
                );
            } else {
                assert!(
                    row.temperature.is_none()
                        && row.residual.is_none()
                        && row.water_activity.is_none(),
                    "{context}: an unavailable boundary carries no numbers"
                );
            }
        }

        let expected = common::expected_record(case, "boundaries");
        assert_eq!(
            result.boundaries.len(),
            expected.len(),
            "{context}: the expected row count"
        );
        for (row, declared) in result.boundaries.iter().zip(expected) {
            let row_context = format!("{context}::{}", row.boundary);
            assert_eq!(
                common::record_name(declared, "boundary"),
                Some(row.boundary.as_str()),
                "{row_context}: the boundary name"
            );
            assert_eq!(
                common::record_name(declared, "status"),
                Some(row.status.as_str()),
                "{row_context}: the status"
            );
            if let Some(want) = common::record_number(declared, "temperature") {
                common::assert_close(
                    row.temperature
                        .expect("the case states a temperature")
                        .value,
                    want,
                    case.tolerance,
                    &format!("{row_context} (temperature)"),
                );
            }
            if let Some(want) = common::record_number(declared, "water_activity") {
                common::assert_close(
                    row.water_activity.expect("the case states an activity"),
                    want,
                    case.tolerance,
                    &format!("{row_context} (water_activity)"),
                );
            }
            if let Some(want) = common::record_name(declared, "diagnostic") {
                assert_eq!(row.diagnostic, want, "{row_context}: the diagnostic");
            }
        }

        if let Some(want) = case.expected_string("model") {
            assert_eq!(result.model, want, "{context}: the model name");
        }
        assert_eq!(
            result.complete,
            result
                .boundaries
                .iter()
                .all(|row| row.status == "converged"),
            "{context}: the flag and the rows disagree"
        );
        assert_eq!(result.mixing_rule, 10.0, "{context}: the mixing rule");
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    let fluid = vec!["methane".to_string(), "water".to_string()];
    let unknown = vec!["unobtainium".to_string(), "water".to_string()];
    let errors: Vec<AzothError> = [
        cpa_water_phase_boundary(&fluid, &[1.0], kelvins(293.15), pascals(5.0e6))
            .expect_err("a composition of the wrong length"),
        cpa_water_phase_boundary(&fluid, &[0.99, 0.02], kelvins(293.15), pascals(5.0e6))
            .expect_err("a composition that does not sum to one"),
        cpa_water_phase_boundary(
            &["methane".to_string()],
            &[1.0],
            kelvins(293.15),
            pascals(5.0e6),
        )
        .expect_err("no water"),
        cpa_water_phase_boundary(&fluid, &[1.0, 0.0], kelvins(293.15), pascals(5.0e6))
            .expect_err("water with no inventory"),
        cpa_water_phase_boundary(&unknown, &[0.5, 0.5], kelvins(293.15), pascals(5.0e6))
            .expect_err("a name the databank does not carry"),
    ]
    .into_iter()
    .collect();

    for error in errors {
        assert!(
            matches!(
                error,
                AzothError::InvalidInput { .. }
                    | AzothError::OutOfRange { .. }
                    | AzothError::PropertyUnavailable { .. }
            ),
            "unexpected error {error:?}"
        );
    }
}
