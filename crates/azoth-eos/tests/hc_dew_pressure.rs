//! Spec-driven tests for the `eos.hc_dew_pressure` model.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{Cubic, databank, hc_dew_pressure, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.hc_dew_pressure";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let names = case
            .list("components")
            .expect("the case declares components");
        let mixture = databank::mixture_of(names, Cubic::Pr, None)
            .expect("the case's components resolve")
            .0;
        let result = hc_dew_pressure(
            &mixture,
            kelvins(common::input(case, "T")),
            case.vector("z").expect("z"),
            pascals(common::input(case, "initial_pressure")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.pressure.value,
            common::expected(case, "pressure"),
            case.tolerance,
            &format!("{context} (P)"),
        );
        for name in ["liquid_composition", "vapour_composition", "k"] {
            let expected = case
                .expected_vector(name)
                .expect("the case declares the expected vector");
            let actual = match name {
                "liquid_composition" => &result.liquid_composition,
                "vapour_composition" => &result.vapour_composition,
                _ => &result.k,
            };
            assert_eq!(actual.len(), expected.len(), "{context} ({name} length)");
            for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                common::assert_close(
                    *actual,
                    *expected,
                    case.tolerance,
                    &format!("{context} ({name}[{index}])"),
                );
            }
        }
        assert_eq!(
            result.supercritical,
            common::expected(case, "supercritical") != 0.0,
            "{context}: the class's supercritical flag"
        );
    }
}

#[test]
fn a_pure_component_at_its_critical_temperature_is_refused() {
    let mixture = databank::mixture_of(&["propane"], Cubic::Pr, None)
        .expect("propane resolves")
        .0;
    let error = hc_dew_pressure(&mixture, kelvins(380.0), &[1.0], pascals(100000.0))
        .expect_err("propane is above its critical temperature");
    match error {
        AzothError::OutOfRange { field, detail, .. } => {
            assert_eq!(field, "T");
            assert!(
                detail.contains("No pure-component saturation pressure"),
                "{detail}"
            );
        }
        other => panic!("expected OutOfRange, got {other:?}"),
    }
}
