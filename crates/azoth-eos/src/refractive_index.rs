//! The refractive-index screens' arithmetic, shared by
//! `eos.refractive_index_from_density`, `eos.refractive_index_onset_from_sara` and
//! `eos.refractive_index_stability`.
//!
//! The source is `RefractiveIndexAsphalteneScreening` at NeqSim `0e34f48`.

use crate::results::RiStability;

/// The class's epsilon, added to every SARA fraction before the ratios and the effects.
const SARA_EPSILON: f64 = 1.0e-10;

/// The class's specific gravity reference density, kg/m3.
const WATER_DENSITY: f64 = 1000.0;

/// The refractive index from density, by the Lorentz-Lorenz form the class uses.
///
/// `n2` is floored at one, so a density past the correlation's domain (where `fri >= 1`
/// makes the ratio negative) answers 1.0.
pub(crate) fn from_density(density: f64) -> f64 {
    let specific_gravity = density / WATER_DENSITY;
    let fri = 0.2898 * specific_gravity + 0.07602 * specific_gravity * specific_gravity;
    let n_squared = (1.0 + 2.0 * fri) / (1.0 - fri);
    n_squared.max(1.0).sqrt()
}

/// The onset refractive index from SARA fractions, as the class uses them.
///
/// The fractions are not renormalised; each is raised by 1e-10, and that epsilon is
/// inside the effects as well as the two ratios. The answer is clamped to `[1.42, 1.55]`.
pub(crate) fn onset_from_sara(
    saturates: f64,
    aromatics: f64,
    resins: f64,
    asphaltenes: f64,
) -> f64 {
    let saturates = saturates + SARA_EPSILON;
    let aromatics = aromatics + SARA_EPSILON;
    let resins = resins + SARA_EPSILON;
    let asphaltenes = asphaltenes + SARA_EPSILON;

    let saturate_aromatic_ratio = saturates / (saturates + aromatics);
    let resin_asphaltene_ratio = resins / asphaltenes;

    let onset = 1.442 + 0.10 * asphaltenes + 0.12 * (saturate_aromatic_ratio - 0.45)
        - 0.008 * (resin_asphaltene_ratio - 1.5).clamp(0.0, 6.0);
    onset.clamp(1.42, 1.55)
}

/// The class's stability classification, by strict `>` on the margin.
///
/// A margin of exactly 0.03 is `Stable`, exactly 0.01 is `Unstable`, and exactly zero is
/// `HighlyUnstable`.
pub(crate) fn classify(margin: f64) -> RiStability {
    if margin > 0.03 {
        RiStability::VeryStable
    } else if margin > 0.02 {
        RiStability::Stable
    } else if margin > 0.01 {
        RiStability::Marginal
    } else if margin > 0.0 {
        RiStability::Unstable
    } else {
        RiStability::HighlyUnstable
    }
}

/// The critical dilution ratio, absent unless the heptane fraction is strictly inside
/// `(0, 1)`.
pub(crate) fn dilution_ratio(heptane_fraction_at_onset: Option<f64>) -> Option<f64> {
    heptane_fraction_at_onset
        .filter(|fraction| *fraction > 0.0 && *fraction < 1.0)
        .map(|fraction| fraction / (1.0 - fraction))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classification_boundaries_are_strict() {
        assert_eq!(classify(0.03), RiStability::Stable);
        assert_eq!(classify(0.02), RiStability::Marginal);
        assert_eq!(classify(0.01), RiStability::Unstable);
        assert_eq!(classify(0.020_000_000_000_000_018), RiStability::Stable);
        assert_eq!(classify(0.010_000_000_000_000_009), RiStability::Marginal);
        assert_eq!(classify(0.0), RiStability::HighlyUnstable);
        assert_eq!(classify(-0.01), RiStability::HighlyUnstable);
    }

    #[test]
    fn the_floor_answers_one_past_the_domain() {
        // fri > 1 makes the ratio negative; the class's own floor answers 1.0.
        assert_eq!(from_density(2400.0), 1.0);
    }

    #[test]
    fn the_dilution_ratio_is_absent_at_the_ends() {
        assert_eq!(dilution_ratio(Some(0.0)), None);
        assert_eq!(dilution_ratio(Some(1.0)), None);
        assert_eq!(dilution_ratio(Some(0.5)), Some(1.0));
        assert_eq!(dilution_ratio(None), None);
    }
}
