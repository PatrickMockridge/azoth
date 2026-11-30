//! Spec-driven tests for the `characterization.refinery_blend_source_ledger` model.

use azoth_characterization::{
    RefineryBlendSourceLedgerResult, RefineryLedgerSource, model_gen, refinery_blend_source_ledger,
};
use azoth_core::spec::{FieldValue, TestCase};
use azoth_core::units::{cubic_meters, kilograms};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_blend_source_ledger";

fn sources_of(case: &TestCase) -> Vec<RefineryLedgerSource> {
    common::record_input(case, "sources")
        .iter()
        .map(|row| RefineryLedgerSource {
            identifier: common::record_name(row, "identifier")
                .expect("every source states an identifier")
                .to_owned(),
            mass_fraction: common::record_number(row, "mass_fraction")
                .expect("every source states a fraction"),
            mass: kilograms(
                common::record_number(row, "mass").expect("every source states a mass"),
            ),
            specific_gravity: common::record_number(row, "specific_gravity")
                .expect("every source states a gravity"),
            additive_volume: cubic_meters(
                common::record_number(row, "additive_volume")
                    .expect("every source states a volume"),
            ),
        })
        .collect()
}

fn call(case: &TestCase) -> RefineryBlendSourceLedgerResult {
    refinery_blend_source_ledger(
        kilograms(common::input(case, "batch_total_mass")),
        cubic_meters(common::input(case, "batch_total_additive_volume")),
        &sources_of(case),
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
        let rows = common::expected_record(case, "receipts");
        assert_eq!(
            result.receipts.len(),
            rows.len(),
            "{context}: receipt count"
        );
        for (index, (got, want)) in result.receipts.iter().zip(rows).enumerate() {
            assert_eq!(
                got.source_index,
                common::record_number(want, "source_index").expect("source_index"),
                "{context}: source_index[{index}]"
            );
            assert_eq!(
                got.identifier,
                common::record_name(want, "identifier").expect("identifier"),
                "{context}: identifier[{index}]"
            );
            for (name, got) in [
                ("mass_fraction", got.mass_fraction),
                ("mass", got.mass.value),
                ("specific_gravity", got.specific_gravity),
                ("additive_volume", got.additive_volume.value),
            ] {
                common::assert_close(
                    got,
                    common::record_number(want, name).expect(name),
                    case.tolerance,
                    &format!("{context}::receipts[{index}].{name}"),
                );
            }
            let contributing = want
                .iter()
                .find(|field| field.name == "contributing")
                .and_then(|field| match field.value {
                    FieldValue::Flag(value) => Some(value),
                    FieldValue::Number(_) | FieldValue::Name(_) => None,
                })
                .expect("the case states contributing");
            assert_eq!(
                got.contributing, contributing,
                "{context}: contributing[{index}]"
            );
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn an_identifier_may_not_repeat_or_carry_whitespace() {
    let source = |identifier: &str| RefineryLedgerSource {
        identifier: identifier.to_owned(),
        mass_fraction: 0.5,
        mass: kilograms(0.5),
        specific_gravity: 0.85,
        additive_volume: cubic_meters(0.5),
    };
    for (identifier, label) in [("A", "duplicate"), (" B", "padded")] {
        let sources = [source("A"), source(identifier)];
        assert!(
            refinery_blend_source_ledger(kilograms(1.0), cubic_meters(1.0), &sources).is_err(),
            "{label} identifier should be refused"
        );
    }
}
