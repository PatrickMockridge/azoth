//! Spec-driven tests for `eos.mineral_h2s_buffer`.

use azoth_core::AzothError;
use azoth_core::units::{bars, kelvins};
use azoth_eos::mineral_h2s_buffer;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.mineral_h2s_buffer";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::MineralH2sBufferResult {
    mineral_h2s_buffer(
        common::input_str(case, "buffer"),
        kelvins(common::input(case, "T")),
        bars(common::input(case, "P")),
        case.input("fugacity_methane").map(bars),
        case.input("fugacity_co2").map(bars),
        case.input("activity_water"),
        case.input("activity_siderite"),
        case.input("activity_pyrite"),
        case.input("activity_troilite"),
        case.input("activity_magnetite"),
        case.input("activity_calcite"),
        case.input("activity_anhydrite"),
    )
    .unwrap_or_else(|e| panic!("test `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = common::spec(spec_gen::specs(), CALC_ID);
    common::assert_skips_are_explained(spec);

    let mut executed = 0;
    for case in spec.all_tests() {
        if !case.is_active() {
            continue;
        }
        match case.kind {
            "worked_example" | "reference" => {
                let result = call(case);
                let context = &format!("{}::{}", spec.id, case.id);
                for (field, value) in [
                    ("ln_k", result.ln_k),
                    ("log10_k", result.log10_k),
                    ("log10_k_uncertainty", result.log10_k_uncertainty),
                    ("standard_gibbs_energy", result.standard_gibbs_energy.value),
                    ("standard_enthalpy", result.standard_enthalpy.value),
                    ("standard_entropy", result.standard_entropy.value),
                    (
                        "condensed_pressure_correction",
                        result.condensed_pressure_correction,
                    ),
                    ("ln_fugacity_quotient", result.ln_fugacity_quotient),
                    ("ln_fugacity", result.ln_fugacity.unwrap_or(f64::NAN)),
                    (
                        "enthalpy_per_mole_h2s",
                        result
                            .enthalpy_per_mole_h2s
                            .map_or(f64::NAN, |value| value.value),
                    ),
                    ("gas_mole_change", result.gas_mole_change),
                ] {
                    if let Some(expected) = case.expected_value(field) {
                        common::assert_close(
                            value,
                            expected,
                            case.tolerance,
                            &format!("{context}::{field}"),
                        );
                    }
                }
                if let Some(expected) = case.expected_value("fugacity") {
                    common::assert_close(
                        result.fugacity.map_or(f64::NAN, |value| value.value),
                        expected * 1.0e5,
                        case.tolerance,
                        &format!("{context}::fugacity"),
                    );
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
                        "activity_water" => Some(case.input("activity_water").unwrap_or(1.0)),
                        "activity_siderite" => Some(case.input("activity_siderite").unwrap_or(1.0)),
                        "activity_pyrite" => Some(case.input("activity_pyrite").unwrap_or(1.0)),
                        "activity_troilite" => Some(case.input("activity_troilite").unwrap_or(1.0)),
                        "activity_magnetite" => {
                            Some(case.input("activity_magnetite").unwrap_or(1.0))
                        }
                        "activity_calcite" => Some(case.input("activity_calcite").unwrap_or(1.0)),
                        "activity_anhydrite" => {
                            Some(case.input("activity_anhydrite").unwrap_or(1.0))
                        }
                        _ => None,
                    },
                    context,
                );
            }
            "property" => match case.property {
                Some("unit_round_trip") => {}
                other => panic!("{}::{}: unhandled property {other:?}", spec.id, case.id),
            },
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(
        executed >= 8,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn the_siderite_magnetite_boundary_has_no_h2s_outputs() {
    let result = mineral_h2s_buffer(
        "siderite-magnetite",
        kelvins(413.15),
        bars(500.0),
        Some(bars(419.1888035464011)),
        Some(bars(12.02909130120789)),
        None,
        Some(0.38),
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the boundary quotient computes");
    assert!(result.ln_fugacity.is_none());
    assert!(result.fugacity.is_none());
    assert!(result.enthalpy_per_mole_h2s.is_none());
    assert!(
        (result.ln_fugacity_quotient + 14.030149431915298).abs() < 1.0e-12,
        "{}",
        result.ln_fugacity_quotient
    );
    assert!((result.gas_mole_change - 12.0).abs() < 1.0e-12);
}

#[test]
fn a_zero_temperature_is_refused() {
    let error = mineral_h2s_buffer(
        "anhydrite-TSR",
        kelvins(0.0),
        bars(100.0),
        Some(bars(10.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("ln K divides by the temperature");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_zero_pressure_is_refused() {
    let error = mineral_h2s_buffer(
        "anhydrite-TSR",
        kelvins(400.0),
        bars(0.0),
        Some(bars(10.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("at zero pressure the constant-volume integral is a negative offset");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_missing_required_fugacity_is_refused() {
    let error = mineral_h2s_buffer(
        "pyrite-siderite",
        kelvins(400.0),
        bars(100.0),
        None,
        Some(bars(1.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("the reaction carries methane");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn a_zero_fugacity_is_refused() {
    let error = mineral_h2s_buffer(
        "pyrite-siderite",
        kelvins(400.0),
        bars(100.0),
        Some(bars(0.0)),
        Some(bars(1.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("a gas fugacity must be positive");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn an_activity_for_a_species_outside_the_buffer_is_refused() {
    let error = mineral_h2s_buffer(
        "pyrite-pyrrhotite",
        kelvins(400.0),
        bars(100.0),
        Some(bars(10.0)),
        Some(bars(1.0)),
        None,
        None,
        None,
        None,
        None,
        Some(0.5),
        None,
    )
    .expect_err("pyrite-pyrrhotite carries no calcite");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn a_zero_activity_is_refused() {
    let error = mineral_h2s_buffer(
        "pyrite-siderite",
        kelvins(400.0),
        bars(100.0),
        Some(bars(10.0)),
        Some(bars(1.0)),
        Some(0.0),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("an activity is positive");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn the_flags_report_the_reaction_state() {
    let inside = mineral_h2s_buffer(
        "pyrite-siderite",
        kelvins(400.0),
        bars(100.0),
        Some(bars(10.0)),
        Some(bars(1.0)),
        Some(0.95),
        Some(0.38),
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert!(inside.within_data_range);
    assert!(inside.metastable_liquid_reference);
    assert!(!inside.uncertainty_complete);

    let outside = mineral_h2s_buffer(
        "pyrite-siderite",
        kelvins(520.0),
        bars(100.0),
        Some(bars(10.0)),
        Some(bars(1.0)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert!(!outside.within_data_range);
}
