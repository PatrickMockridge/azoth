//! The asphaltene ids' guards, and the two case flags the Rust case table cannot carry.
//!
//! The values are the spec cases, run through `test_model_cases.py` and
//! `test_cross_impl.py` against both kernels; what a case cannot pin is a refusal and
//! the `asphaltene_liquid_split` flag.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::asphaltene_solid::AsphalteneComponent;
use azoth_eos::{asphaltene_solid_calibration, asphaltene_solid_model, asphaltene_solid_onset};

fn methane() -> AsphalteneComponent {
    AsphalteneComponent {
        name: "methane".to_owned(),
        pseudo_component: false,
        moles: 1.0,
        molar_mass: None,
        critical_temperature: None,
        critical_pressure: None,
        acentric_factor: None,
        attractive_m: None,
        normal_liquid_density: None,
    }
}

fn asphaltene() -> AsphalteneComponent {
    AsphalteneComponent {
        name: "Asphaltene_PC".to_owned(),
        pseudo_component: true,
        moles: 0.01,
        molar_mass: Some(1.0),
        critical_temperature: Some(1015.0),
        critical_pressure: Some(1.57e6),
        acentric_factor: Some(1.5),
        attractive_m: Some(2.445),
        normal_liquid_density: Some(1150.0),
    }
}

fn calibrate(
    rows: &[AsphalteneComponent],
    lower: Option<f64>,
    second: (Option<f64>, Option<f64>),
    fit: Option<&[AsphalteneComponent]>,
) -> azoth_core::Result<azoth_eos::AsphalteneSolidCalibrationResult> {
    asphaltene_solid_calibration(
        rows,
        "srk",
        None,
        None,
        kelvins(363.15),
        pascals(2.5e7),
        lower.map(pascals),
        second.0.map(kelvins),
        second.1.map(pascals),
        fit,
        fit.map(|_| kelvins(363.15)),
        fit.map(|_| pascals(2.5e7)),
        fit.map(|_| pascals(6.0e7)),
        fit.map(|_| pascals(2.0e6)),
    )
}

#[test]
fn a_fluid_without_an_asphaltene_is_refused() {
    let rows = [methane()];
    let err = calibrate(&rows, None, (None, None), None).expect_err("no asphaltene");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn a_pseudo_row_without_constants_is_refused() {
    let mut row = asphaltene();
    row.critical_pressure = None;
    let rows = [methane(), row];
    let err = calibrate(&rows, None, (None, None), None).expect_err("no Pc");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn the_lower_onset_must_be_below_the_anchor() {
    let rows = [methane(), asphaltene()];
    let err = calibrate(&rows, Some(3.0e7), (None, None), None).expect_err("lower above");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn the_second_temperature_must_differ() {
    let rows = [methane(), asphaltene()];
    let err =
        calibrate(&rows, None, (Some(363.15), Some(2.2e7)), None).expect_err("same temperature");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn the_exponent_fit_refuses_the_calibration_fluid() {
    let rows = [methane(), asphaltene()];
    let err = calibrate(&rows, None, (None, None), Some(&rows)).expect_err("calibration fluid");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn a_non_positive_step_is_refused() {
    let rows = [methane(), asphaltene()];
    let err = asphaltene_solid_onset(
        &rows,
        "srk",
        8.695_652_173_913_044e-4,
        -29.0,
        kelvins(363.15),
        pascals(2.5e7),
        kelvins(363.15),
        pascals(5.0e7),
        pascals(2.0e6),
        pascals(0.0),
        None,
        None,
        None,
    )
    .expect_err("zero step");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn a_calibrated_state_answers_finitely() {
    let rows = [methane(), asphaltene()];
    let calibrated = calibrate(&rows, None, (None, None), None).expect("computes");
    let state = asphaltene_solid_model(
        &rows,
        "srk",
        calibrated.solid_molar_volume,
        calibrated.ln_reference_fugacity,
        kelvins(calibrated.reference_temperature),
        pascals(calibrated.reference_pressure),
        kelvins(363.15),
        pascals(2.5e7),
        None,
        Some(calibrated.kij_exponent),
        Some(calibrated.solid_enthalpy),
    )
    .expect("computes");
    assert!(state.ln_asphaltene_fugacity.is_finite());
    assert!(state.ln_solid_fugacity.is_finite());
    assert!(state.precipitated_fraction.is_finite());
    assert!((0.0..=1.0).contains(&state.precipitated_fraction));
}
