//! The De Boer pair's absences and enum contract.
//!
//! The values themselves are the spec cases, which `test_model_cases.py` and
//! `test_cross_impl.py` run through both kernels; what a case cannot state is an absent
//! API gravity, the enum's spelling, and the class's own description strings.

use azoth_core::units::{kilograms_per_cubic_meter, pascals};
use azoth_eos::de_boer_asphaltene_screening::de_boer_asphaltene_screening;
use azoth_eos::de_boer_boundaries::de_boer_boundaries;
use azoth_eos::results::DeBoerRisk;

fn screening(
    reservoir_bar: f64,
    saturation_bar: f64,
    density: f64,
    content: Option<f64>,
) -> azoth_eos::results::DeBoerAsphalteneScreeningResult {
    de_boer_asphaltene_screening(
        pascals(reservoir_bar * 1.0e5),
        pascals(saturation_bar * 1.0e5),
        kilograms_per_cubic_meter(density),
        content,
    )
    .expect("computes")
}

#[test]
fn the_api_is_absent_when_the_specific_gravity_is_not_positive() {
    for density in [0.0, -100.0] {
        let result = screening(400.0, 150.0, density, None);
        assert!(result.api_gravity.is_none(), "density {density}");
    }
    let result = screening(400.0, 150.0, 850.0, None);
    assert!((result.api_gravity.expect("present") - 34.970_588_235_294_116).abs() < 1.0e-12);
}

#[test]
fn a_negative_undersaturation_is_floored_at_zero_and_is_no_problem() {
    let result = screening(100.0, 150.0, 850.0, None);
    assert_eq!(result.risk, DeBoerRisk::NoProblem);
    assert_eq!(result.risk.as_str(), "no_problem");
    assert_eq!(
        result.risk_description,
        "No Problem - Asphaltene precipitation unlikely"
    );
    assert_eq!(result.risk_index, 0.0);
    assert!((result.undersaturation_pressure.value + 5.0e6).abs() < 1.0e-6);
}

#[test]
fn every_band_carries_its_own_description() {
    let cases = [
        (
            DeBoerRisk::NoProblem,
            "no_problem",
            "No Problem - Asphaltene precipitation unlikely",
        ),
        (
            DeBoerRisk::SlightProblem,
            "slight_problem",
            "Slight Problem - Minor asphaltene issues possible",
        ),
        (
            DeBoerRisk::ModerateProblem,
            "moderate_problem",
            "Moderate Problem - Asphaltene management recommended",
        ),
        (
            DeBoerRisk::SevereProblem,
            "severe_problem",
            "Severe Problem - Significant asphaltene precipitation expected",
        ),
    ];
    for (risk, spelling, description) in cases {
        assert_eq!(risk.as_str(), spelling);
        assert_eq!(risk.description(), description);
    }
    let result = screening(600.0, 100.0, 700.0, None);
    assert_eq!(result.risk, DeBoerRisk::SevereProblem);
    assert_eq!(
        result.risk_description,
        DeBoerRisk::SevereProblem.description()
    );
}

#[test]
fn the_boundaries_are_ordered_and_in_pascals() {
    let result = de_boer_boundaries(kilograms_per_cubic_meter(700.0)).expect("computes");
    assert!(result.no_problem_pressure.value <= result.slight_pressure.value);
    assert!(result.slight_pressure.value <= result.severe_pressure.value);
    assert!((result.no_problem_pressure.value - 9.000_000_000_000_034e6).abs() < 1.0e-6);
}
