//! The De Boer plot's boundaries and risk arithmetic, shared by
//! `eos.de_boer_boundaries` and `eos.de_boer_asphaltene_screening`.
//!
//! The source is `DeBoerAsphalteneScreening` at NeqSim `0e34f48`, whose coefficients are
//! digitised from de Boer et al. (1995). The quadratics answer **bar** at a density in
//! kg/m3; the ids convert at the boundary.

use crate::results::DeBoerRisk;

/// The severe boundary's `(a, b, c)`, bar.
const SEVERE: (f64, f64, f64) = (3.5e-3, -4.0, 1250.0);
/// The slight boundary's `(a, b, c)`, bar.
const SLIGHT: (f64, f64, f64) = (2.0e-3, -2.3, 720.0);
/// The no-problem boundary's `(a, b, c)`, bar.
const NO_PROBLEM: (f64, f64, f64) = (1.2e-3, -1.2, 350.0);

/// The class's minimum critical undersaturation, bar; the source's unreachable fallback.
pub(crate) const MINIMUM_CRITICAL_BAR: f64 = 50.0;

fn quadratic(density: f64, (a, b, c): (f64, f64, f64)) -> f64 {
    a * density * density + b * density + c
}

/// The three undersaturation boundaries at a density, in bar.
///
/// Ordered so that `no_problem <= slight <= severe`: the fitted no-problem curve lies
/// above the slight curve between about 587 and 788 kg/m3, so it is capped at the slight
/// boundary, and where they cross the slight band has zero width.
pub(crate) fn boundaries_bar(density: f64) -> [f64; 3] {
    let severe = quadratic(density, SEVERE);
    let slight = quadratic(density, SLIGHT);
    let no_problem = quadratic(density, NO_PROBLEM).min(slight);
    [no_problem, slight, severe.max(slight)]
}

/// The class's risk classification, by the capped boundaries.
pub(crate) fn classify(delta_bar: f64, bounds: [f64; 3]) -> DeBoerRisk {
    if delta_bar >= bounds[2].max(0.0) {
        DeBoerRisk::SevereProblem
    } else if delta_bar >= bounds[1].max(0.0) {
        DeBoerRisk::ModerateProblem
    } else if delta_bar >= bounds[0].max(0.0) {
        DeBoerRisk::SlightProblem
    } else {
        DeBoerRisk::NoProblem
    }
}

/// The class's risk index: the undersaturation over the critical one, scaled by the
/// asphaltene content and floored at zero.
///
/// 2 wt% asphaltenes leave it unchanged and 5 wt% double it; below 0.5 the multiplier is
/// floored. A critical undersaturation that is not positive falls back to 50 bar, which
/// the quadratics' negative discriminants make unreachable for a finite density.
pub(crate) fn risk_index(delta_bar: f64, critical_bar: f64, asphaltene_content: f64) -> f64 {
    let critical = if critical_bar <= 0.0 {
        MINIMUM_CRITICAL_BAR
    } else {
        critical_bar
    };
    let mut index = delta_bar / critical;
    if asphaltene_content > 0.0 {
        let multiplier = (1.0 + (asphaltene_content - 0.02) / 0.03).max(0.5);
        index *= multiplier;
    }
    index.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_non_positive_critical_falls_back_to_fifty_bar() {
        // The fallback is unreachable from a finite density - all three quadratics have
        // negative discriminants - so it is pinned here rather than through an id.
        assert_eq!(risk_index(100.0, -1.0, 0.0), 2.0);
        assert_eq!(risk_index(100.0, 0.0, 0.0), 2.0);
    }

    #[test]
    fn the_content_multiplier_is_floored_at_a_half() {
        // 1 + (0.001 - 0.02)/0.03 is 0.366..., floored to 0.5.
        assert!((risk_index(200.0, 120.0, 0.001) - 100.0 / 120.0).abs() < 1.0e-15);
    }

    #[test]
    fn the_cap_orders_the_triple() {
        let bounds = boundaries_bar(700.0);
        assert_eq!(bounds[0], bounds[1]);
        assert!(bounds[2] > bounds[1]);
    }
}
