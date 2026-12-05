//! Spec-driven tests for the `eos.cricondentherm_refinement` model.
//!
//! SPDX-License-Identifier: AGPL-3.0-only

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{Cubic, cricondentherm_refinement, databank, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.cricondentherm_refinement";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let names = case
            .list("components")
            .expect("the case declares components");
        let cubic = match case.string("eos").unwrap_or("pr") {
            "pr" => Cubic::Pr,
            "srk" => Cubic::Srk,
            other => panic!("case `{}` names an unsupported cubic {other:?}", case.id),
        };
        let mixture = databank::mixture_of(names, cubic, None)
            .expect("the case's components resolve")
            .0;
        let t_seed = common::input(case, "T");
        let result = cricondentherm_refinement(
            &mixture,
            kelvins(t_seed),
            pascals(common::input(case, "P")),
            case.vector("z").expect("z"),
            case.vector("x").expect("x"),
            case.vector("y").expect("y"),
            common::input(case, "beta"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.temperature.value,
            common::expected(case, "temperature"),
            case.tolerance,
            &format!("{context} (T)"),
        );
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
        common::assert_close(
            result.vapour_fraction,
            common::expected(case, "vapour_fraction"),
            case.tolerance,
            &format!("{context} (vapour_fraction)"),
        );

        // The old pin returned the seed unchanged; at 588eeac the corrector must move it.
        assert!(
            (result.temperature.value - t_seed).abs() > 1e-6
                || (result.pressure.value - common::input(case, "P")).abs() > 1e-3,
            "{context}: the refinement returned its seed"
        );
    }
}
