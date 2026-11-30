//! Spec-driven tests for the `characterization.refinery_assay_blend` model.

use azoth_characterization::{
    RefineryAssayBlendResult, RefineryBlendSource, model_gen, refinery_assay_blend,
};
use azoth_core::spec::TestCase;
use azoth_core::units::kilograms;
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_assay_blend";

fn sources_of(case: &TestCase) -> Vec<RefineryBlendSource> {
    common::record_input(case, "sources")
        .iter()
        .map(|row| RefineryBlendSource {
            mass: kilograms(
                common::record_number(row, "mass").expect("every source states a mass"),
            ),
            specific_gravity: common::record_number(row, "specific_gravity"),
            sulfur_mass_fraction: common::record_number(row, "sulfur_mass_fraction"),
            nitrogen_mass_fraction: common::record_number(row, "nitrogen_mass_fraction"),
        })
        .collect()
}

fn call(case: &TestCase) -> RefineryAssayBlendResult {
    refinery_assay_blend(&sources_of(case))
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        let expected = case
            .expected_vector("mass_fraction")
            .expect("mass_fraction");
        assert_eq!(
            result.mass_fraction.len(),
            expected.len(),
            "{context}: source count"
        );
        for (index, (got, want)) in result.mass_fraction.iter().zip(expected).enumerate() {
            common::assert_close(
                *got,
                *want,
                case.tolerance,
                &format!("{context}::w[{index}]"),
            );
        }
        for (name, got) in [
            ("specific_gravity", result.specific_gravity),
            ("api_gravity", result.api_gravity),
            ("density", result.density.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context}::{name}"),
            );
        }
        for (name, got) in [
            ("sulfur_mass_fraction", result.sulfur_mass_fraction),
            ("nitrogen_mass_fraction", result.nitrogen_mass_fraction),
            ("sulfur_mass_percent", result.sulfur_mass_percent),
            ("nitrogen_mass_percent", result.nitrogen_mass_percent),
        ] {
            if let Some(want) = case.expected_value(name) {
                common::assert_close(
                    got.expect("the case states the quality"),
                    want,
                    case.tolerance,
                    &format!("{context}::{name}"),
                );
            }
        }
        // The flag is self-asserted: the generator does not carry a boolean into `expected`.
        assert_eq!(
            result.qualities_available,
            case.id == "with_qualities",
            "{context}: qualities_available"
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_zero_mass_source_is_retained_but_not_read() {
    let result = refinery_assay_blend(&[
        RefineryBlendSource {
            mass: kilograms(1.0),
            specific_gravity: Some(0.85),
            sulfur_mass_fraction: Some(0.01),
            nitrogen_mass_fraction: Some(0.001),
        },
        RefineryBlendSource {
            mass: kilograms(0.0),
            specific_gravity: None,
            sulfur_mass_fraction: None,
            nitrogen_mass_fraction: None,
        },
    ])
    .expect("computes");
    assert_eq!(result.mass_fraction, vec![1.0, 0.0]);
    assert!((result.specific_gravity - 0.85).abs() < 1e-15);
    assert_eq!(result.sulfur_mass_fraction, Some(0.01));
}
