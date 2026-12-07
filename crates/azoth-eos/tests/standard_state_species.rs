//! Spec-driven tests for `eos.standard_state_species`.

use azoth_core::AzothError;
use azoth_core::units::{bars, kelvins};
use azoth_eos::spec_gen;
use azoth_eos::standard_state_species;
use azoth_test_support as common;

const CALC_ID: &str = "eos.standard_state_species";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::StandardStateSpeciesResult {
    standard_state_species(
        common::input_str(case, "species"),
        kelvins(common::input(case, "T")),
        bars(common::input(case, "P")),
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
                let fields = [
                    ("heat_capacity", Some(result.heat_capacity.value)),
                    ("enthalpy_change", Some(result.enthalpy_change.value)),
                    ("entropy", Some(result.entropy.value)),
                    (
                        "apparent_gibbs_energy",
                        Some(result.apparent_gibbs_energy.value),
                    ),
                    ("pressure_integral", Some(result.pressure_integral.value)),
                    (
                        "formation_enthalpy_298",
                        Some(result.formation_enthalpy_298.value),
                    ),
                    ("entropy_298", Some(result.entropy_298.value)),
                    (
                        "formation_enthalpy_uncertainty",
                        result
                            .formation_enthalpy_uncertainty
                            .map(|value| value.value),
                    ),
                    (
                        "entropy_uncertainty",
                        result.entropy_uncertainty.map(|value| value.value),
                    ),
                    (
                        "minimum_temperature",
                        Some(result.minimum_temperature.value),
                    ),
                    (
                        "maximum_temperature",
                        Some(result.maximum_temperature.value),
                    ),
                ];
                for (field, value) in fields {
                    if let Some(expected) = case.expected_value(field) {
                        let value = value.unwrap_or_else(|| {
                            panic!("{context}::{field}: expected a value the result does not carry")
                        });
                        common::assert_close(
                            value,
                            expected,
                            case.tolerance,
                            &format!("{context}::{field}"),
                        );
                    }
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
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
fn a_zero_temperature_is_refused() {
    let error = standard_state_species("troilite", kelvins(0.0), bars(1.0))
        .expect_err("zero kelvin divides the heat-capacity forms by zero");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn a_zero_pressure_is_refused() {
    let error = standard_state_species("troilite", kelvins(298.15), bars(0.0))
        .expect_err("at zero pressure the constant-volume integral is a negative offset");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}

#[test]
fn an_unknown_species_is_refused() {
    let error = standard_state_species("nope", kelvins(298.15), bars(1.0))
        .expect_err("the class has no default row");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn the_range_flag_follows_the_tabulated_edges() {
    let inside = standard_state_species("pyrite", kelvins(297.7), bars(1.0)).unwrap();
    assert!(inside.within_data_range);
    let below = standard_state_species("pyrite", kelvins(297.6), bars(1.0)).unwrap();
    assert!(!below.within_data_range);
    let extrapolated = standard_state_species("troilite", kelvins(1500.0), bars(1.0)).unwrap();
    assert!(!extrapolated.within_data_range);
}

#[test]
fn the_metastable_reference_starts_above_one_bar_boiling() {
    let below = standard_state_species("water", kelvins(372.7559), bars(1.0)).unwrap();
    assert!(!below.metastable_liquid_reference);
    let above = standard_state_species("water", kelvins(373.15), bars(1.0)).unwrap();
    assert!(above.metastable_liquid_reference);
}

#[test]
fn the_phase_and_pressure_model_are_the_rows() {
    let troilite = standard_state_species("troilite", kelvins(298.15), bars(1.0)).unwrap();
    assert_eq!(troilite.reference_phase.as_str(), "solid");
    assert_eq!(troilite.pressure_model.as_str(), "constant_volume");
    let water = standard_state_species("water", kelvins(298.15), bars(1.0)).unwrap();
    assert_eq!(water.reference_phase.as_str(), "liquid");
    assert_eq!(water.pressure_model.as_str(), "iapws_if97_liquid_water");
    let methane = standard_state_species("methane", kelvins(298.15), bars(1.0)).unwrap();
    assert_eq!(methane.pressure_model.as_str(), "ideal_gas");
}
