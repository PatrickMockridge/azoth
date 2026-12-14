//! Spec-driven tests for the `eos.amine_alkaline_reserve` model.

use azoth_core::WarningCode;
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, kilograms_per_cubic_meter, kilograms_per_mole};
use azoth_eos::amine_alkaline_reserve;
use azoth_eos::model_gen;
use azoth_eos::results::AmineAlkalineReserveResult;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.amine_alkaline_reserve";

fn compute(case: &TestCase) -> AmineAlkalineReserveResult {
    amine_alkaline_reserve(
        common::input(case, "measured_ph"),
        kelvins(common::input(case, "measurement_temperature")),
        kelvins(common::input(case, "operating_temperature")),
        case.string("amine"),
        case.input("glycol_mass_fraction"),
        case.input("acid_load").map(kilograms_per_cubic_meter),
        case.input("acid_molar_mass").map(kilograms_per_mole),
    )
    .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = compute(case);
        let context = format!("{}::{}", spec.id, case.id);
        for (name, actual) in [
            ("pka_at_measurement", result.pka_at_measurement),
            (
                "measured_ph_at_zero_margin",
                result.measured_ph_at_zero_margin,
            ),
            (
                "free_base_fraction_as_found",
                result.free_base_fraction_as_found,
            ),
            (
                "free_base_fraction_at_zero_margin",
                result.free_base_fraction_at_zero_margin,
            ),
        ] {
            common::assert_close(
                actual,
                common::expected(case, name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        for (name, actual) in [
            ("reserve_spent_fraction", result.reserve_spent_fraction),
            (
                "reserve_remaining_fraction",
                result.reserve_remaining_fraction,
            ),
        ] {
            match (case.expected_value(name), actual) {
                (Some(expected), Some(actual)) => common::assert_close(
                    actual,
                    expected,
                    case.tolerance,
                    &format!("{context} ({name})"),
                ),
                (None, None) => {}
                other => panic!("{context}: `{name}` disagrees with the case: {other:?}"),
            }
        }
        for (name, actual) in [
            (
                "remaining_acid_capacity",
                result.remaining_acid_capacity.map(|value| value.value),
            ),
            (
                "remaining_acid_capacity_molar",
                result
                    .remaining_acid_capacity_molar
                    .map(|value| value.value),
            ),
            (
                "derived_amine_inventory",
                result.derived_amine_inventory.map(|value| value.value),
            ),
        ] {
            match (case.expected_value(name), actual) {
                (Some(expected), Some(actual)) => common::assert_close(
                    actual,
                    expected,
                    case.tolerance,
                    &format!("{context} ({name})"),
                ),
                (None, None) => {}
                other => panic!("{context}: `{name}` disagrees with the case: {other:?}"),
            }
        }
        common::assert_consistent(&result, &context);
    }
}

fn reserve(
    measured_ph: f64,
    measurement_temperature: f64,
    operating_temperature: f64,
    amine: Option<&str>,
    glycol: Option<f64>,
    acid_load: Option<f64>,
    acid_molar_mass: Option<f64>,
) -> AmineAlkalineReserveResult {
    amine_alkaline_reserve(
        measured_ph,
        kelvins(measurement_temperature),
        kelvins(operating_temperature),
        amine,
        glycol,
        acid_load.map(kilograms_per_cubic_meter),
        acid_molar_mass.map(kilograms_per_mole),
    )
    .expect("state computes")
}

fn has_field_warning(result: &AmineAlkalineReserveResult, field: &str) -> bool {
    result.warnings.iter().any(|warning| {
        warning.code == WarningCode::OutOfValidRange && warning.field.as_deref() == Some(field)
    })
}

#[test]
fn optional_outputs_are_absent_when_the_class_returns_nan() {
    let no_acid = reserve(8.7, 293.15, 423.15, Some("dea"), Some(0.0), None, None);
    assert!(no_acid.remaining_acid_capacity.is_none());
    assert!(no_acid.remaining_acid_capacity_molar.is_none());
    assert!(no_acid.derived_amine_inventory.is_none());
    assert!(no_acid.reserve_spent_fraction.is_some());

    let acid_only = reserve(
        8.7,
        293.15,
        423.15,
        Some("dea"),
        Some(0.0),
        Some(0.31),
        None,
    );
    assert!(acid_only.remaining_acid_capacity.is_some());
    assert!(acid_only.remaining_acid_capacity_molar.is_none());
    assert!(acid_only.derived_amine_inventory.is_none());

    let molar_only = reserve(
        8.7,
        293.15,
        423.15,
        Some("dea"),
        Some(0.0),
        None,
        Some(0.05203),
    );
    assert!(molar_only.remaining_acid_capacity.is_none());
    assert!(molar_only.remaining_acid_capacity_molar.is_none());
    assert!(molar_only.derived_amine_inventory.is_none());
}

#[test]
fn the_capacity_converts_mg_per_litre_and_mmol_per_litre_to_si() {
    // 310 mg/L is 0.31 kg/m3 and 52.03 g/mol is 0.05203 kg/mol; the captured
    // 68.255... mg/L capacity is 0.068255... kg/m3.
    let result = reserve(
        8.7,
        293.15,
        423.15,
        Some("dea"),
        Some(0.0),
        Some(0.31),
        Some(0.05203),
    );
    common::assert_close(
        result.remaining_acid_capacity.expect("capacity").value,
        0.068_255_212_486_377_67,
        1.0e-12,
        "remaining capacity",
    );
    common::assert_close(
        result
            .remaining_acid_capacity_molar
            .expect("molar capacity")
            .value,
        1.311_843_407_387_616,
        1.0e-12,
        "remaining molar capacity",
    );
    common::assert_close(
        result.derived_amine_inventory.expect("inventory").value,
        8.668_029_513_249_93,
        1.0e-12,
        "derived inventory",
    );
}

#[test]
fn the_fixed_bisection_matches_the_capture_at_a_cooler_temperature() {
    let result = reserve(8.7, 293.15, 373.15, Some("dea"), Some(0.0), None, None);
    common::assert_close(
        result.measured_ph_at_zero_margin,
        7.813_005_136_908_172,
        1.0e-12,
        "dea zero-margin pH at 100 C",
    );
    let mdea = reserve(8.7, 293.15, 423.15, Some("mdea"), Some(0.0), None, None);
    common::assert_close(
        mdea.measured_ph_at_zero_margin,
        8.940_653_906_821_403,
        1.0e-12,
        "mdea zero-margin pH at 150 C",
    );
}

#[test]
fn the_negative_margin_warning_fires_and_outputs_stay_unclamped() {
    let result = reserve(
        6.5,
        293.15,
        423.15,
        Some("dea"),
        Some(0.0),
        Some(0.31),
        Some(0.05203),
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.message.contains("below neutrality")),
        "the negative-margin note should be present"
    );
    assert!(result.reserve_spent_fraction.expect("spent") > 1.0);
    assert!(result.remaining_acid_capacity.expect("capacity").value < 0.0);
}

#[test]
fn refuses_bad_amines_and_out_of_range_inputs() {
    assert!(
        amine_alkaline_reserve(
            8.7,
            kelvins(293.15),
            kelvins(423.15),
            Some("tea"),
            None,
            None,
            None
        )
        .is_err()
    );
    assert!(
        amine_alkaline_reserve(
            8.7,
            kelvins(293.15),
            kelvins(423.15),
            None,
            None,
            Some(kilograms_per_cubic_meter(0.0)),
            Some(kilograms_per_mole(0.05203))
        )
        .is_err()
    );
    assert!(
        amine_alkaline_reserve(
            8.7,
            kelvins(293.15),
            kelvins(423.15),
            None,
            None,
            Some(kilograms_per_cubic_meter(-1.0)),
            Some(kilograms_per_mole(0.05203))
        )
        .is_err()
    );
    assert!(
        amine_alkaline_reserve(
            8.7,
            kelvins(293.15),
            kelvins(423.15),
            None,
            None,
            Some(kilograms_per_cubic_meter(0.31)),
            Some(kilograms_per_mole(0.0))
        )
        .is_err()
    );
    assert!(
        amine_alkaline_reserve(8.7, kelvins(0.0), kelvins(423.15), None, None, None, None).is_err()
    );
}

#[test]
fn the_range_warnings_are_the_declared_fields() {
    let hot = reserve(8.7, 293.15, 443.15, Some("dea"), Some(0.45), None, None);
    assert!(has_field_warning(&hot, "operating_temperature"));
    assert!(has_field_warning(&hot, "glycol_mass_fraction"));
}
