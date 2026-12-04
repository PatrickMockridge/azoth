//! The refractive-index trio's absences and enum contract.
//!
//! The values themselves are the spec cases, which `test_model_cases.py` and
//! `test_cross_impl.py` run through both kernels; what a case cannot state is an absent
//! margin or dilution ratio, the enum's spelling, and the class's own descriptions.

use azoth_core::units::kilograms_per_cubic_meter;
use azoth_eos::refractive_index_from_density::refractive_index_from_density;
use azoth_eos::refractive_index_onset_from_sara::refractive_index_onset_from_sara;
use azoth_eos::refractive_index_stability::refractive_index_stability;
use azoth_eos::results::RiStability;

#[test]
fn a_missing_refractive_index_answers_the_marginal_default() {
    for (oil, onset) in [(None, Some(1.47)), (Some(1.50), None), (None, None)] {
        let result = refractive_index_stability(oil, onset, None).expect("computes");
        assert!(result.stability_margin.is_none());
        assert_eq!(result.stability, RiStability::Marginal);
        assert_eq!(
            result.stability_description,
            "Marginal - Small RI margin, monitor during pressure changes"
        );
    }
}

#[test]
fn the_dilution_ratio_is_absent_at_both_ends() {
    for fraction in [0.0, 1.0] {
        let result = refractive_index_stability(None, None, Some(fraction)).expect("computes");
        assert!(
            result.critical_dilution_ratio.is_none(),
            "fraction {fraction}"
        );
    }
    let result = refractive_index_stability(None, None, Some(0.5)).expect("computes");
    assert_eq!(result.critical_dilution_ratio, Some(1.0));
}

#[test]
fn every_band_carries_its_own_description() {
    let cases = [
        (RiStability::VeryStable, "very_stable"),
        (RiStability::Stable, "stable"),
        (RiStability::Marginal, "marginal"),
        (RiStability::Unstable, "unstable"),
        (RiStability::HighlyUnstable, "highly_unstable"),
    ];
    for (stability, spelling) in cases {
        assert_eq!(stability.as_str(), spelling);
        assert!(stability.description().contains('-'));
    }
    let result = refractive_index_stability(Some(1.50), Some(1.47), None).expect("computes");
    assert_eq!(result.stability, RiStability::VeryStable);
    assert_eq!(
        result.stability_description,
        RiStability::VeryStable.description()
    );
}

#[test]
fn the_density_correlation_floors_at_one_past_its_domain() {
    let result =
        refractive_index_from_density(kilograms_per_cubic_meter(2400.0)).expect("computes");
    assert_eq!(result.refractive_index, 1.0);
}

#[test]
fn the_sara_correlation_clamps_at_both_ends() {
    let low = refractive_index_onset_from_sara(0.0, 1.0, 0.0, 0.01).expect("computes");
    assert_eq!(low.onset_refractive_index, 1.42);
    let high = refractive_index_onset_from_sara(0.90, 0.10, 0.0, 0.90).expect("computes");
    assert_eq!(high.onset_refractive_index, 1.55);
}
