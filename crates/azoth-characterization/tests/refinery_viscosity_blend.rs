//! Spec-driven tests for the `characterization.refinery_viscosity_blend` model.

use azoth_characterization::{
    RefineryViscosityBlendResult, RefineryViscositySource, model_gen, refinery_viscosity_blend,
};
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, kilograms, square_meters_per_second};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_viscosity_blend";

fn sources_of(case: &TestCase) -> Vec<RefineryViscositySource> {
    common::record_input(case, "sources")
        .iter()
        .map(|row| RefineryViscositySource {
            mass: kilograms(
                common::record_number(row, "mass").expect("every source states a mass"),
            ),
            kinematic_viscosity: common::record_number(row, "kinematic_viscosity")
                .map(square_meters_per_second),
        })
        .collect()
}

fn call(case: &TestCase) -> RefineryViscosityBlendResult {
    refinery_viscosity_blend(
        &sources_of(case),
        kelvins(common::input(case, "temperature")),
    )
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
            (
                "viscosity_blending_number",
                result.viscosity_blending_number,
            ),
            ("kinematic_viscosity", result.kinematic_viscosity.value),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context}::{name}"),
            );
        }
        if let Some(rows) = case.expected_record("source_blending_numbers") {
            assert_eq!(
                result.source_blending_numbers.len(),
                rows.len(),
                "{context}: number rows"
            );
            for (row, (got, want)) in result.source_blending_numbers.iter().zip(rows).enumerate() {
                let index = common::record_number(want, "source_index").expect("source_index");
                assert_eq!(got.source_index, index, "{context}: source_index[{row}]");
                assert_eq!(
                    got.blending_number,
                    common::record_number(want, "blending_number"),
                    "{context}: blending_number[{row}]"
                );
            }
        }
        common::assert_consistent(&result, context);
    }
}
