//! `eos.srk_surface_tension_influence` against `cubic_component_probe.tsv`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_surface_tension_influence;

#[test]
fn methane_300k() {
    let result = srk_surface_tension_influence(
        kelvins(190.56),
        pascals(4.599e6),
        0.0115,
        kelvins(300.0),
        "default",
    )
    .unwrap();
    assert!((result.influence_parameter - 9.634812734820117e-21).abs() < 1e-28);
}

#[test]
fn the_three_name_rules_are_fixed() {
    let water = srk_surface_tension_influence(
        kelvins(647.14),
        pascals(22.064e6),
        0.3443,
        kelvins(300.0),
        "water",
    )
    .unwrap();
    assert!((water.influence_parameter - 1.9939776242117276e-20).abs() < 1e-32);
    let meg =
        srk_surface_tension_influence(kelvins(720.0), pascals(8.0e6), 0.9, kelvins(300.0), "meg")
            .unwrap();
    assert!((meg.influence_parameter - 9.784248343727627e-20).abs() < 1e-32);
    let teg =
        srk_surface_tension_influence(kelvins(750.0), pascals(3.0e6), 1.2, kelvins(400.0), "teg")
            .unwrap();
    assert!((teg.influence_parameter - 9.01662233371129e-19).abs() < 1e-31);
}

#[test]
fn a_role_that_is_not_one_is_refused() {
    assert!(
        srk_surface_tension_influence(
            kelvins(190.56),
            pascals(4.599e6),
            0.0115,
            kelvins(300.0),
            "oil"
        )
        .is_err()
    );
}
