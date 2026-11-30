//! Spec-driven tests for the `characterization.refinery_linear_blend_optimizer` model.

use azoth_characterization::{
    RefineryLinearBlendOptimizerResult, RefineryOptimizerSource, model_gen,
    refinery_linear_blend_optimizer,
};
use azoth_core::AzothError;
use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, square_meters_per_second};
use azoth_test_support as common;

const MODEL_ID: &str = "characterization.refinery_linear_blend_optimizer";

fn sources_of(case: &TestCase) -> Vec<RefineryOptimizerSource> {
    common::record_input(case, "sources")
        .iter()
        .map(|row| RefineryOptimizerSource {
            cost_per_mass: common::record_number(row, "cost_per_mass").expect("cost"),
            specific_gravity: common::record_number(row, "specific_gravity").expect("gravity"),
            sulfur_mass_fraction: common::record_number(row, "sulfur_mass_fraction")
                .expect("sulfur"),
            nitrogen_mass_fraction: common::record_number(row, "nitrogen_mass_fraction")
                .expect("nitrogen"),
            kinematic_viscosity: square_meters_per_second(
                common::record_number(row, "kinematic_viscosity").expect("viscosity"),
            ),
        })
        .collect()
}

fn call(case: &TestCase) -> RefineryLinearBlendOptimizerResult {
    refinery_linear_blend_optimizer(
        &sources_of(case),
        kelvins(common::input(case, "temperature")),
        common::input(case, "minimum_api_gravity"),
        common::input(case, "maximum_api_gravity"),
        common::input(case, "maximum_sulfur_mass_fraction"),
        common::input(case, "maximum_nitrogen_mass_fraction"),
        square_meters_per_second(common::input(case, "minimum_kinematic_viscosity")),
        square_meters_per_second(common::input(case, "maximum_kinematic_viscosity")),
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
        if let Some(expected) = case.expected_vector("source_mass_fraction") {
            assert_eq!(
                result.source_mass_fraction.len(),
                expected.len(),
                "{context}: sources"
            );
            for (index, (got, want)) in result.source_mass_fraction.iter().zip(expected).enumerate()
            {
                common::assert_close(
                    *got,
                    *want,
                    case.tolerance,
                    &format!("{context}::w[{index}]"),
                );
            }
        }
        for (name, got) in [
            ("specific_gravity", result.specific_gravity),
            ("api_gravity", result.api_gravity),
            ("sulfur_mass_fraction", result.sulfur_mass_fraction),
            ("nitrogen_mass_fraction", result.nitrogen_mass_fraction),
            ("kinematic_viscosity", result.kinematic_viscosity.value),
            ("unit_cost_per_mass", result.unit_cost_per_mass),
            ("temperature", result.temperature.value),
            ("api_lower_margin", result.api_lower_margin),
            ("api_upper_margin", result.api_upper_margin),
            ("sulfur_margin", result.sulfur_margin),
            ("nitrogen_margin", result.nitrogen_margin),
            (
                "viscosity_lower_margin",
                result.viscosity_lower_margin.value,
            ),
            (
                "viscosity_upper_margin",
                result.viscosity_upper_margin.value,
            ),
        ] {
            if let Some(want) = case.expected_value(name) {
                common::assert_close(got, want, case.tolerance, &format!("{context}::{name}"));
            }
        }

        // The flags are self-asserted: the generator does not carry a boolean into `expected`.
        let degenerate = case.id == "degenerate_equal_costs";
        assert_eq!(
            result.unique_optimum, !degenerate,
            "{context}: unique_optimum"
        );
        if !degenerate {
            let (minimum_api, maximum_viscosity) = match case.id {
                "api_bound" => (true, false),
                "four_sources_active_viscosity" => (false, true),
                _ => (false, false),
            };
            assert_eq!(
                result.is_minimum_api_binding, minimum_api,
                "{context}: is_minimum_api_binding"
            );
            assert_eq!(
                result.is_maximum_viscosity_binding, maximum_viscosity,
                "{context}: is_maximum_viscosity_binding"
            );
            for (name, value) in [
                ("is_maximum_api_binding", result.is_maximum_api_binding),
                ("is_sulfur_binding", result.is_sulfur_binding),
                ("is_nitrogen_binding", result.is_nitrogen_binding),
                (
                    "is_minimum_viscosity_binding",
                    result.is_minimum_viscosity_binding,
                ),
            ] {
                assert!(!value, "{context}: {name} should not be binding");
            }
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn an_infeasible_blend_is_refused_by_name() {
    let sources = [
        RefineryOptimizerSource {
            cost_per_mass: 1.0,
            specific_gravity: 0.85,
            sulfur_mass_fraction: 0.005,
            nitrogen_mass_fraction: 0.0005,
            kinematic_viscosity: square_meters_per_second(3.0e-6),
        },
        RefineryOptimizerSource {
            cost_per_mass: 1.0,
            specific_gravity: 0.90,
            sulfur_mass_fraction: 0.010,
            nitrogen_mass_fraction: 0.0010,
            kinematic_viscosity: square_meters_per_second(5.0e-6),
        },
    ];
    let error = refinery_linear_blend_optimizer(
        &sources,
        kelvins(313.15),
        0.0,
        60.0,
        0.001,
        0.0015,
        square_meters_per_second(2.5e-6),
        square_meters_per_second(3.0e-5),
    )
    .expect_err("no source is under one-tenth of a percent sulfur");
    assert!(matches!(error, AzothError::InvalidInput { .. }));
    assert!(error.to_string().contains("no feasible"));
}
