//! Spec-driven tests for the `characterization.refinery_blend_batch` model.

use azoth_characterization::{
    RefineryBatchSource, RefineryBlendBatchResult, model_gen, refinery_blend_batch,
};
use azoth_core::spec::TestCase;
use azoth_core::units::kilograms;
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_blend_batch";

fn sources_of(case: &TestCase) -> Vec<RefineryBatchSource> {
    common::record_input(case, "sources")
        .iter()
        .map(|row| RefineryBatchSource {
            mass_fraction: common::record_number(row, "mass_fraction")
                .expect("every source states a fraction"),
            specific_gravity: common::record_number(row, "specific_gravity"),
        })
        .collect()
}

fn call(case: &TestCase) -> RefineryBlendBatchResult {
    refinery_blend_batch(
        kilograms(common::input(case, "total_mass")),
        &sources_of(case),
        case.input("unit_cost_per_mass"),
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
        for (name, got) in [
            ("total_additive_volume", result.total_additive_volume.value),
            ("specific_gravity", result.specific_gravity),
        ] {
            common::assert_close(
                got,
                case.expected_value(name).expect(name),
                case.tolerance,
                &format!("{context}::{name}"),
            );
        }
        let rows = common::expected_record(case, "sources");
        assert_eq!(result.sources.len(), rows.len(), "{context}: receipt count");
        for (index, (got, want)) in result.sources.iter().zip(rows).enumerate() {
            let want_index = common::record_number(want, "source_index").expect("source_index");
            assert_eq!(
                got.source_index, want_index,
                "{context}: source_index[{index}]"
            );
            for (name, got) in [
                ("mass_fraction", got.mass_fraction),
                ("mass", got.mass.value),
                ("additive_volume", got.additive_volume.value),
            ] {
                common::assert_close(
                    got,
                    common::record_number(want, name).expect(name),
                    case.tolerance,
                    &format!("{context}::sources[{index}].{name}"),
                );
            }
            assert_eq!(
                got.specific_gravity,
                common::record_number(want, "specific_gravity"),
                "{context}: specific_gravity[{index}]"
            );
        }
        // Self-asserted: the generator does not carry a boolean into `expected`.
        assert!(!result.has_cost, "{context}: has_cost");
        assert_eq!(result.unit_cost_per_mass, None, "{context}: unit cost");
        assert_eq!(result.total_cost, None, "{context}: total cost");
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_cost_arm_scales_the_unit_cost_by_the_batch_mass() {
    let result = refinery_blend_batch(
        kilograms(1000.0),
        &[RefineryBatchSource {
            mass_fraction: 1.0,
            specific_gravity: Some(0.85),
        }],
        Some(2.5),
    )
    .expect("computes");
    assert!(result.has_cost);
    assert_eq!(result.unit_cost_per_mass, Some(2.5));
    assert_eq!(result.total_cost, Some(2500.0));
}
