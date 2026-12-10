//! Spec-driven tests for the `eos.flory_huggins_asphaltene` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{
    cubic_meters_per_mole, kelvins, kilograms_per_cubic_meter, kilograms_per_mole, pascals,
};
use azoth_eos::{flory_huggins_asphaltene, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.flory_huggins_asphaltene";

fn names(case: &TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn run(case: &TestCase) -> azoth_core::Result<azoth_eos::FloryHugginsAsphalteneResult> {
    flory_huggins_asphaltene(
        &names(case),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("z").expect("z"),
        common::input_str(case, "eos"),
        cubic_meters_per_mole(common::input(case, "asphalt_molar_volume")),
        common::input(case, "asphaltene_solubility_parameter"),
        kilograms_per_mole(common::input(case, "asphaltene_molar_mass")),
        kilograms_per_cubic_meter(common::input(case, "asphaltene_density")),
        common::input(case, "asphaltene_mass_fraction"),
        common::input(case, "delta_rho_coefficient_a"),
        common::input(case, "delta_rho_coefficient_b"),
        kelvins(common::input(case, "reference_temperature")),
        common::input(case, "temperature_coefficient"),
        common::input_str(case, "solubility_parameter_method"),
        case.flag("live_oil_basis").expect("live_oil_basis"),
        common::input(case, "number_of_asphaltene_fractions"),
        common::input(case, "distribution_shape"),
    )
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = run(case)
            .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("oil_density", result.oil_density.value),
            ("oil_molar_volume", result.oil_molar_volume.value),
            ("oil_mass_ratio", result.oil_mass_ratio),
            (
                "liquid_solubility_parameter",
                result.liquid_solubility_parameter,
            ),
            ("chi", result.chi),
            (
                "max_dissolved_volume_fraction",
                result.max_dissolved_volume_fraction,
            ),
            (
                "precipitated_mass_fraction",
                result.precipitated_mass_fraction,
            ),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual,
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    let components = vec!["methane".to_string()];
    let arguments = || {
        (
            cubic_meters_per_mole(6.82e-4),
            21.0,
            kilograms_per_mole(0.75),
            kilograms_per_cubic_meter(1100.0),
            0.05,
            0.017347,
            2.904,
            kelvins(298.15),
            0.0,
            "density_correlation",
            true,
            1.0,
            2.5,
        )
    };
    let error = |z: &[f64], components: &[String], eos: &str| {
        let (
            volume,
            delta,
            mass,
            density,
            fraction,
            a,
            b,
            reference,
            coefficient,
            method,
            live,
            count,
            shape,
        ) = arguments();
        flory_huggins_asphaltene(
            components,
            kelvins(333.15),
            pascals(1.0e7),
            z,
            eos,
            volume,
            delta,
            mass,
            density,
            fraction,
            a,
            b,
            reference,
            coefficient,
            method,
            live,
            count,
            shape,
        )
    };
    let errors = [
        error(&[0.5], &components, "srk").expect_err("composition does not sum to one"),
        error(&[1.0], &["unobtainium".to_string()], "srk").expect_err("unknown component"),
        error(&[1.0], &components, "rk").expect_err("a cubic the model does not run"),
        flory_huggins_asphaltene(
            &components,
            kelvins(0.0),
            pascals(1.0e7),
            &[1.0],
            "srk",
            cubic_meters_per_mole(6.82e-4),
            21.0,
            kilograms_per_mole(0.75),
            kilograms_per_cubic_meter(1100.0),
            0.05,
            0.017347,
            2.904,
            kelvins(298.15),
            0.0,
            "density_correlation",
            true,
            1.5,
            2.5,
        )
        .expect_err("a fractional slice count"),
        flory_huggins_asphaltene(
            &components,
            kelvins(333.15),
            pascals(1.0e7),
            &[1.0],
            "srk",
            cubic_meters_per_mole(6.82e-4),
            21.0,
            kilograms_per_mole(0.75),
            kilograms_per_cubic_meter(1100.0),
            0.05,
            0.017347,
            2.904,
            kelvins(298.15),
            0.0,
            "not_a_method",
            true,
            1.0,
            2.5,
        )
        .expect_err("an unknown solubility-parameter method"),
    ];
    for error in errors {
        assert!(
            matches!(
                error,
                azoth_core::AzothError::InvalidInput { .. }
                    | azoth_core::AzothError::OutOfRange { .. }
                    | azoth_core::AzothError::PropertyUnavailable { .. }
            ),
            "unexpected error {error:?}"
        );
    }
}
