//! The naphthenate ids' guards and the fit's rejection contract.
//!
//! The values themselves are the spec cases, which `test_model_cases.py` and
//! `test_cross_impl.py` run through both kernels; what a case cannot pin is a refusal,
//! the empty vectors of a rejected fit, and the class's own warning text.

use azoth_core::units::kelvins;
use azoth_core::{AzothError, WarningCode};
use azoth_eos::naphthenate_model_fitting::{
    NaphthenateMassObservation, NaphthenateOnsetObservation, NaphthenateParameterRow,
    NaphthenateScenarioRow, naphthenate_model_fitting,
};
use azoth_eos::{NaphthenateRisk, naphthenate_precipitation_model};

fn model(
    total_acid_number: f64,
    arn: f64,
    calcium: f64,
    water_ph: Option<f64>,
    ph_source: Option<&str>,
    co2: Option<f64>,
) -> azoth_core::Result<azoth_eos::NaphthenatePrecipitationModelResult> {
    naphthenate_precipitation_model(
        0.5,
        0.5,
        850.0,
        total_acid_number,
        0.3,
        arn,
        1.23,
        calcium,
        10.0,
        0.5,
        kelvins(333.15),
        None,
        ph_source,
        water_ph,
        co2,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
}

fn scenario(total_acid_number: f64, arn: f64, calcium: f64) -> NaphthenateScenarioRow {
    NaphthenateScenarioRow {
        oil_volume: 0.5,
        water_volume: 0.5,
        oil_density: 850.0,
        total_acid_number,
        acid_molar_mass: 0.3,
        arn_concentration: arn,
        arn_molar_mass: 1.23,
        calcium_concentration: calcium,
        sodium_concentration: 10.0,
        bicarbonate_concentration: 0.5,
        ionic_strength: None,
        temperature: 333.15,
        ph_source: "given".to_owned(),
        water_ph: 6.0,
        co2_partial_pressure: None,
        pka: 4.9,
        log_partition_coefficient: None,
        pksp_calcium_soap: 10.0,
        pk_arn: 14.4,
        calcium_soap_dissolution_enthalpy: 0.0,
        arn_formation_enthalpy: 0.0,
        calibrated: false,
    }
}

#[test]
fn the_reference_state_is_the_captures() {
    let result = model(1.0e-3, 1.0e-5, 1.0, Some(6.0), None, None).expect("computes");
    assert_eq!(result.risk, NaphthenateRisk::ArnDepositRisk);
    assert_eq!(
        result.risk_description,
        "ARN calcium naphthenate deposition"
    );
    assert!((result.precipitated_arn_fraction - 0.20857819156217750).abs() < 1.0e-9);
    assert!((result.ionic_strength - 509.8257614702223).abs() < 1.0e-9);
    // The class's two warnings: the Davies band and the screening parameters.
    assert_eq!(result.warnings.len(), 2);
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.code == WarningCode::OutOfValidRange
                && warning.message.contains("Ionic strength 0.51 mol/L"))
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.code == WarningCode::MissingEvidence
                && warning.message.contains("Default screening parameters"))
    );
}

#[test]
fn a_calibrated_scenario_drops_the_screening_warning() {
    let result = naphthenate_precipitation_model(
        0.5,
        0.5,
        850.0,
        1.0e-3,
        0.3,
        1.0e-5,
        1.23,
        1.0,
        10.0,
        0.5,
        kelvins(333.15),
        None,
        None,
        Some(6.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(true),
    )
    .expect("computes");
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].code, WarningCode::OutOfValidRange);
}

#[test]
fn the_model_refuses_its_guards() {
    // A negative density is outside the spec's valid range.
    let err = model(-1.0e-3, 0.0, 1.0, Some(6.0), None, None).expect_err("negative acid");
    assert!(matches!(err, AzothError::OutOfRange { .. }));
    // The CO2 arm needs a positive pressure.
    let err = model(1.0e-3, 0.0, 1.0, None, Some("co2"), Some(0.0)).expect_err("no CO2");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
    let err = model(1.0e-3, 0.0, 1.0, None, Some("ph"), None).expect_err("unknown source");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
    // A non-finite value violates every bound it is checked against, so the spec's
    // range check refuses it before the class's own finiteness sweep runs.
    let err = model(f64::NAN, 0.0, 1.0, Some(6.0), None, None).expect_err("NaN acid");
    assert!(matches!(err, AzothError::OutOfRange { .. }));
}

#[test]
fn the_fit_refuses_its_guards() {
    let rows = [scenario(1.0e-3, 1.0e-5, 1.0)];
    let err = naphthenate_model_fitting(&rows, None, None, None, None, None, &[], None)
        .expect_err("no parameters");
    assert!(matches!(err, AzothError::InvalidInput { .. }));

    let err = naphthenate_model_fitting(
        &rows,
        None,
        None,
        None,
        None,
        None,
        &[NaphthenateParameterRow {
            parameter: "pka_ish".to_owned(),
        }],
        None,
    )
    .expect_err("unknown parameter");
    assert!(matches!(err, AzothError::InvalidInput { .. }));

    let err = naphthenate_model_fitting(
        &rows,
        None,
        None,
        None,
        None,
        None,
        &[NaphthenateParameterRow {
            parameter: "pk_arn".to_owned(),
        }],
        None,
    )
    .expect_err("no observations");
    assert!(matches!(err, AzothError::InvalidInput { .. }));

    let err = naphthenate_model_fitting(
        &rows,
        Some(&[NaphthenateMassObservation {
            scenario: 0.0,
            measured: 1.0,
            standard_deviation: 0.0,
        }]),
        None,
        None,
        None,
        None,
        &[NaphthenateParameterRow {
            parameter: "pk_arn".to_owned(),
        }],
        None,
    )
    .expect_err("zero sigma");
    assert!(matches!(err, AzothError::InvalidInput { .. }));

    let err = naphthenate_model_fitting(
        &rows,
        Some(&[NaphthenateMassObservation {
            scenario: 3.0,
            measured: 1.0,
            standard_deviation: 0.1,
        }]),
        None,
        None,
        None,
        None,
        &[NaphthenateParameterRow {
            parameter: "pk_arn".to_owned(),
        }],
        None,
    )
    .expect_err("row outside the scenarios");
    assert!(matches!(err, AzothError::InvalidInput { .. }));

    let err = naphthenate_model_fitting(
        &rows,
        None,
        None,
        None,
        None,
        Some(&[NaphthenateOnsetObservation {
            scenario: 0.0,
            onset: "soap".to_owned(),
            measured: 6.0,
            standard_deviation: 0.1,
        }]),
        &[NaphthenateParameterRow {
            parameter: "pk_arn".to_owned(),
        }],
        None,
    )
    .expect_err("unknown onset");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn a_rejected_fit_carries_no_parameters() {
    // An ARN onset with no ARN has no model value, so the fit is rejected.
    let rows = [scenario(1.0e-5, 0.0, 1.0)];
    let result = naphthenate_model_fitting(
        &rows,
        None,
        None,
        None,
        None,
        Some(&[NaphthenateOnsetObservation {
            scenario: 0.0,
            onset: "arn".to_owned(),
            measured: 6.0,
            standard_deviation: 0.1,
        }]),
        &[NaphthenateParameterRow {
            parameter: "pk_arn".to_owned(),
        }],
        None,
    )
    .expect("the fit answers");
    assert!(!result.converged);
    assert!(result.fitted_parameters.is_empty());
    assert!(result.calculated_values.is_empty());
    assert!(result.chi_square.is_none());
    assert!(result.root_mean_square_weighted_residual.is_none());
}

#[test]
fn the_unreached_soap_onset_is_fitted() {
    let rows = [scenario(1.0e-5, 0.0, 1.0)];
    let result = naphthenate_model_fitting(
        &rows,
        None,
        None,
        None,
        None,
        Some(&[NaphthenateOnsetObservation {
            scenario: 0.0,
            onset: "calcium_soap".to_owned(),
            measured: 9.0,
            standard_deviation: 0.1,
        }]),
        &[NaphthenateParameterRow {
            parameter: "pksp_calcium_soap".to_owned(),
        }],
        None,
    )
    .expect("the fit answers");
    assert!(result.converged);
    assert!((result.fitted_parameters[0].value - 10.484827584056130).abs() < 1.0e-8);
    assert!((result.calculated_values[0] - 9.0).abs() < 1.0e-8);
}
