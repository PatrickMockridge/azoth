//! Spec-driven tests for the `eos.amine_system` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::AmineSystemResult;
use azoth_eos::amine_system;
use azoth_eos::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.amine_system";

fn compute(case: &TestCase) -> AmineSystemResult {
    amine_system(
        common::input_str(case, "amine_type"),
        case.input("temperature").map(kelvins),
        case.input("pressure").map(pascals),
        case.input("amine_mass_fraction"),
        case.input("co2_loading"),
        case.input("h2s_loading"),
        case.input("piperazine_mass_fraction"),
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
        for name in [
            "temperature",
            "pressure",
            "total_moles",
            "amine_mol_fraction",
            "water_mol_fraction",
            "effective_water_mol_fraction",
            "co2_mol_fraction",
            "h2s_mol_fraction",
            "piperazine_mol_fraction",
            "heat_amine_mass_fraction",
            "heat_co2_loading",
            "amine_molar_mass",
            "heat_of_absorption_co2",
            "heat_of_absorption_h2s",
            "total_heat_released",
        ] {
            let actual = match name {
                "temperature" => result.temperature.value,
                "pressure" => result.pressure.value,
                "total_moles" => result.total_moles.value,
                "amine_mol_fraction" => result.amine_mol_fraction,
                "water_mol_fraction" => result.water_mol_fraction,
                "effective_water_mol_fraction" => result.effective_water_mol_fraction,
                "co2_mol_fraction" => result.co2_mol_fraction,
                "h2s_mol_fraction" => result.h2s_mol_fraction,
                "piperazine_mol_fraction" => result.piperazine_mol_fraction,
                "heat_amine_mass_fraction" => result.heat_amine_mass_fraction,
                "heat_co2_loading" => result.heat_co2_loading,
                "amine_molar_mass" => result.amine_molar_mass.value,
                "heat_of_absorption_co2" => result.heat_of_absorption_co2.value,
                "heat_of_absorption_h2s" => result.heat_of_absorption_h2s.value,
                "total_heat_released" => result.total_heat_released.value,
                other => panic!("unknown output `{other}`"),
            };
            common::assert_close(
                actual,
                common::expected(case, name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        match (
            case.expected_value("co2_partial_pressure"),
            result.co2_partial_pressure,
        ) {
            (Some(expected), Some(actual)) => common::assert_close(
                actual.value,
                expected,
                case.tolerance,
                &format!("{context} (co2_partial_pressure)"),
            ),
            (None, None) => {}
            other => panic!("{context}: the partial pressure disagrees with the case: {other:?}"),
        }
        assert_eq!(
            result.ke_amine_type.as_str(),
            case.expected_string("ke_amine_type")
                .expect("ke_amine_type"),
            "{context}",
        );
        common::assert_consistent(&result, &context);
    }
}

fn compute_parts(
    amine_type: &str,
    mass_fraction: Option<f64>,
    co2: Option<f64>,
    h2s: Option<f64>,
    piperazine: Option<f64>,
) -> AmineSystemResult {
    amine_system(amine_type, None, None, mass_fraction, co2, h2s, piperazine)
        .expect("the state should compute")
}

fn names(result: &AmineSystemResult) -> Vec<&str> {
    result.components.iter().map(String::as_str).collect()
}

#[test]
fn the_components_follow_the_class_add_order() {
    let mdea = compute_parts("mdea", Some(0.50), Some(0.4), None, None);
    assert_eq!(
        names(&mdea),
        [
            "CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"
        ]
    );

    let default_mea = compute_parts("mea", None, None, None, None);
    assert_eq!(
        names(&default_mea),
        [
            "water", "MEA+", "MEACOO-", "H3O+", "OH-", "HCO3-", "CO3--", "CO2"
        ]
    );

    let dea = compute_parts("dea", None, None, None, None);
    assert_eq!(
        names(&dea),
        [
            "water", "DEA+", "DEACOO-", "H3O+", "OH-", "HCO3-", "CO3--", "DEA", "CO2"
        ]
    );

    let amdea = compute_parts("amdea", Some(0.45), Some(0.3), None, Some(0.05));
    assert_eq!(
        names(&amdea),
        [
            "CO2",
            "water",
            "MDEA",
            "MDEA+",
            "Piperazine",
            "Piperazine+",
            "PZCOO-",
            "H3O+",
            "OH-",
            "HCO3-",
            "CO3--",
        ]
    );

    let sulfide = compute_parts("mdea", None, None, Some(0.1), None);
    assert_eq!(
        names(&sulfide),
        [
            "water", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--", "HS-", "S--", "CO2", "MDEA", "H2S"
        ]
    );
}

#[test]
fn the_amounts_are_the_class_mole_fractions_and_traces() {
    let result = compute_parts("mdea", Some(0.50), Some(0.4), None, None);
    assert!((result.total_moles.value - 1.052_531_437_944_231_9).abs() < 1.0e-15);
    assert_eq!(result.component_moles.len(), result.components.len());
    let mole = |index: usize| result.component_moles[index].value;
    assert!((mole(0) - result.co2_mol_fraction).abs() < 1.0e-18);
    assert!((mole(1) - result.effective_water_mol_fraction).abs() < 1.0e-18);
    assert!((mole(2) - result.amine_mol_fraction).abs() < 1.0e-18);
    assert!((mole(3) - 1.0e-20).abs() < 1.0e-30);

    let default_mea = compute_parts("mea", None, None, None, None);
    assert!((default_mea.total_moles.value - 0.700_000_000_1).abs() < 1.0e-15);
    assert_eq!(
        default_mea.components.last().map(String::as_str),
        Some("CO2")
    );
    assert!((default_mea.component_moles.last().expect("present").value - 1.0e-10).abs() < 1.0e-20);
}

#[test]
fn no_concentration_publishes_no_partial_pressure() {
    for mass_fraction in [None, Some(0.0)] {
        let result = compute_parts("mdea", mass_fraction, Some(0.4), None, None);
        assert_eq!(result.co2_partial_pressure, None);
        let expected_heat = if mass_fraction.is_none() { 0.30 } else { 0.0 };
        assert!((result.heat_amine_mass_fraction - expected_heat).abs() < 1.0e-15);
        assert!((result.heat_co2_loading - 0.4).abs() < 1.0e-15);
    }
}

#[test]
fn the_heat_calculator_keeps_its_own_defaults() {
    let unset = compute_parts("mea", None, None, None, None);
    assert!((unset.heat_amine_mass_fraction - 0.30).abs() < 1.0e-15);
    assert!(unset.heat_co2_loading.abs() < 1.0e-15);

    let set = compute_parts("mea", Some(0.30), Some(0.4), None, None);
    assert!((set.heat_amine_mass_fraction - 0.30).abs() < 1.0e-15);
    assert!((set.heat_co2_loading - 0.4).abs() < 1.0e-15);
}

#[test]
fn h2s_loading_sets_the_flag_and_adds_the_sulfide_ions() {
    let no_concentration = compute_parts("mea", None, None, Some(0.1), None);
    assert!(no_concentration.has_h2s);
    assert!(no_concentration.h2s_mol_fraction.abs() < 1.0e-15);
    assert!(no_concentration.components.iter().any(|name| name == "HS-"));
    assert!(no_concentration.components.iter().any(|name| name == "S--"));
    assert_eq!(
        no_concentration.components.last().map(String::as_str),
        Some("H2S")
    );

    let unloaded = compute_parts("mea", Some(0.30), None, None, None);
    assert!(!unloaded.has_h2s);
    assert!(!unloaded.components.iter().any(|name| name == "HS-"));
}

#[test]
fn piperazine_is_computed_for_every_amine_and_read_for_amdea() {
    let mdea = compute_parts("mdea", Some(0.30), Some(0.0), None, Some(0.05));
    assert!(mdea.piperazine_mol_fraction > 0.0);
    assert!(!mdea.components.iter().any(|name| name == "Piperazine"));

    let amdea = compute_parts("amdea", Some(0.30), Some(0.0), None, Some(0.05));
    assert!((amdea.piperazine_mol_fraction - 0.010_887_334_370_797_893).abs() < 1.0e-15);
    assert!(amdea.components.iter().any(|name| name == "Piperazine"));
}

#[test]
fn refuses_an_unknown_amine_and_non_positive_states() {
    assert!(amine_system("tea", None, None, None, None, None, None).is_err());
    assert!(amine_system("mea", Some(kelvins(0.0)), None, None, None, None, None).is_err());
    assert!(amine_system("mea", None, Some(pascals(0.0)), None, None, None, None).is_err());
    assert!(amine_system("mea", None, None, Some(0.3), Some(-0.1), None, None).is_err());
    assert!(amine_system("mea", None, None, Some(f64::NAN), None, None, None).is_err());
}
