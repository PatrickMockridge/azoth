//! Spec-driven tests for the `characterization.wax_characterise` model.
//!
//! Every expected value is a row of `validation/neqsim/captures/wax_row_probe.tsv`.

use azoth_characterization::{
    WaxCharacteriseResult, WaxFraction, WaxFractionRow, model_gen, wax_characterise,
};
use azoth_core::spec::{FieldValue, RecordField, TestCase};
use azoth_core::units::{
    joules_per_mole, kelvins, kilograms_per_cubic_meter, kilograms_per_mole, pascals,
};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.wax_characterise";

/// One declared flag of a record row.
fn flag(row: &[RecordField], name: &str) -> Option<bool> {
    row.iter()
        .find(|field| field.name == name)
        .and_then(|field| match field.value {
            FieldValue::Flag(value) => Some(value),
            FieldValue::Name(_) | FieldValue::Number(_) => None,
        })
}

/// One record as the kernel takes it.
fn row(record: &[RecordField]) -> WaxFractionRow {
    let number = |name: &str| common::record_number(record, name);
    WaxFractionRow {
        name: common::record_name(record, "name")
            .expect("every row is named")
            .to_string(),
        moles: number("moles").expect("every row states its moles"),
        molar_mass: kilograms_per_mole(
            number("molar_mass").expect("every row states a molar mass"),
        ),
        density: kilograms_per_cubic_meter(number("density").expect("every row states a density")),
        critical_pressure: pascals(
            number("critical_pressure").expect("every row states a critical pressure"),
        ),
        pseudo_component: flag(record, "pseudo_component").expect("every row states its kind"),
        wax_former: flag(record, "wax_former").expect("every row states whether it forms wax"),
        triple_point_temperature: number("triple_point_temperature").map(kelvins),
        heat_of_fusion: number("heat_of_fusion").map(joules_per_mole),
    }
}

/// The slate a case declares.
fn rows(case: &TestCase) -> Vec<WaxFractionRow> {
    common::record_input(case, "components")
        .iter()
        .map(|record| row(record))
        .collect()
}

fn call(case: &TestCase) -> WaxCharacteriseResult {
    wax_characterise(&rows(case), None, None, None, None, None)
        .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

/// One answer row against the case's own, absence included.
fn assert_row(expected: &[RecordField], answer: &WaxFraction, at: &str, tolerance: f64) {
    assert_eq!(
        answer.name,
        common::record_name(expected, "name").expect("every row is named"),
        "{at}: the name"
    );
    let number = |name: &str| common::record_number(expected, name);
    for (label, got, want) in [
        ("moles", answer.moles, number("moles")),
        ("molar_mass", answer.molar_mass.value, number("molar_mass")),
        ("density", answer.density.value, number("density")),
        (
            "critical_pressure",
            answer.critical_pressure.value,
            number("critical_pressure"),
        ),
    ] {
        common::assert_close(
            got,
            want.unwrap_or_else(|| panic!("{at}: every row states {label}")),
            tolerance,
            &format!("{at}::{label}"),
        );
    }
    for (label, got, want) in [
        (
            "pseudo_component",
            Some(answer.pseudo_component),
            flag(expected, "pseudo_component"),
        ),
        (
            "wax_former",
            Some(answer.wax_former),
            flag(expected, "wax_former"),
        ),
    ] {
        assert_eq!(got, want, "{at}::{label}");
    }
    // **Absence is per row**, which is the record kind's whole point.
    for (label, got, name) in [
        (
            "triple_point_temperature",
            answer.triple_point_temperature.map(|q| q.value),
            "triple_point_temperature",
        ),
        (
            "heat_of_fusion",
            answer.heat_of_fusion.map(|q| q.value),
            "heat_of_fusion",
        ),
    ] {
        match (got, number(name)) {
            (Some(got), Some(want)) => {
                common::assert_close(got, want, tolerance, &format!("{at}::{label}"))
            }
            (None, None) => {}
            (got, want) => panic!("{at}::{label}: {got:?} against {want:?}"),
        }
    }
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = format!("{}::{}", spec.id, case.id);
        let expected = common::expected_record(case, "components");
        assert_eq!(
            result.components.len(),
            expected.len(),
            "{context}: the row count"
        );
        for (index, (answer, record)) in result.components.iter().zip(expected).enumerate() {
            assert_row(
                record,
                answer,
                &format!("{context}::components[{index}]"),
                case.tolerance,
            );
        }
        common::assert_consistent(&result, &context);
    }
}

#[test]
fn a_second_call_on_the_answer_changes_nothing() {
    // **The pair branch is the identity on its own output**, which is what makes the id a
    // function of the slate rather than of class state. The first case has seven pairs.
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    let first = call(&spec.cases[0]);
    let again: Vec<WaxFractionRow> = first
        .components
        .iter()
        .map(|answer| WaxFractionRow {
            name: answer.name.clone(),
            moles: answer.moles,
            molar_mass: answer.molar_mass,
            density: answer.density,
            critical_pressure: answer.critical_pressure,
            pseudo_component: answer.pseudo_component,
            wax_former: answer.wax_former,
            triple_point_temperature: answer.triple_point_temperature,
            heat_of_fusion: answer.heat_of_fusion,
        })
        .collect();
    let second = wax_characterise(&again, None, None, None, None, None)
        .expect("the answer is a slate the kernel takes");
    assert_eq!(first.components.len(), second.components.len());
    for (before, after) in first.components.iter().zip(&second.components) {
        assert_eq!(before.name, after.name, "the row order");
        common::assert_close(before.moles, after.moles, 1.0e-12, "moles");
        if let (Some(before), Some(after)) = (before.heat_of_fusion, after.heat_of_fusion) {
            common::assert_close(before.value, after.value, 1.0e-12, "heat_of_fusion");
        }
    }
}

#[test]
fn a_split_conserves_each_pair() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    let case = &spec.cases[0];
    let result = call(case);
    for parent in rows(case).iter().filter(|row| row.pseudo_component) {
        let child = result
            .components
            .iter()
            .find(|row| row.name == format!("wax{}", parent.name))
            .unwrap_or_else(|| panic!("{} is split and should have a child", parent.name));
        let parent_after = result
            .components
            .iter()
            .find(|row| row.name == parent.name)
            .expect("a parent stays in the slate");
        common::assert_close(
            parent_after.moles + child.moles,
            parent.moles,
            1.0e-12,
            &format!("{} and its child", parent.name),
        );
        assert_eq!(
            child.molar_mass.value, parent.molar_mass.value,
            "{}: the child keeps the parent's molar mass",
            parent.name
        );
    }
}
