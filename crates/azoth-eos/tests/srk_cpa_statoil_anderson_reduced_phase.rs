use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_cpa_statoil_anderson_phase::srk_cpa_statoil_anderson_phase;
use azoth_eos::srk_cpa_statoil_anderson_reduced_phase::srk_cpa_statoil_anderson_reduced_phase;
use azoth_eos::srk_cpa_statoil_phase::srk_cpa_statoil_phase;

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1.0e-300)
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn reduced_anderson_matches_the_capture() {
    let liquid = srk_cpa_statoil_anderson_reduced_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    assert!(relative(liquid.z_factor, 0.0009409128237829594) < 2.0e-5);
    assert!(relative(liquid.h_res.value, -39247.985342422864) < 2.0e-5);
    assert!(relative(liquid.s_res.value, -109.47322094548481) < 2.0e-5);

    let meg = srk_cpa_statoil_anderson_reduced_phase(
        &names(&["water", "MEG"]),
        kelvins(300.0),
        pascals(2.0e6),
        &[0.5, 0.5],
        "liquid",
    )
    .unwrap();
    assert!(relative(meg.z_factor, 0.030518344692186793) < 2.0e-5);
    assert!(relative(meg.h_res.value, -55332.33990417752) < 2.0e-5);
    assert!(relative(meg.s_res.value, -108.55263270751837) < 2.0e-5);
}

#[test]
fn reduced_anderson_equals_the_statoil_and_mixing_models() {
    let components = names(&["water", "methanol"]);
    let reduced = srk_cpa_statoil_anderson_reduced_phase(
        &components,
        kelvins(340.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &components,
        kelvins(340.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    let mixing = srk_cpa_statoil_anderson_phase(
        &components,
        kelvins(340.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    assert!(relative(reduced.z_factor, statoil.z_factor) < 1.0e-10);
    assert!(relative(reduced.z_factor, mixing.z_factor) < 1.0e-10);
    assert!(relative(reduced.h_res.value, statoil.h_res.value) < 1.0e-10);
    assert!(relative(reduced.s_res.value, mixing.s_res.value) < 1.0e-10);
    for ((a, b), c) in reduced
        .ln_phi
        .iter()
        .zip(&statoil.ln_phi)
        .zip(&mixing.ln_phi)
    {
        assert!(relative(*a, *b) < 1.0e-10);
        assert!(relative(*a, *c) < 1.0e-10);
    }
}

#[test]
fn no_reduction_and_no_sites_take_the_parent_path() {
    let methanol = names(&["methanol"]);
    let reduced = srk_cpa_statoil_anderson_reduced_phase(
        &methanol,
        kelvins(300.0),
        pascals(1.0e6),
        &[1.0],
        "liquid",
    )
    .unwrap();
    let statoil =
        srk_cpa_statoil_phase(&methanol, kelvins(300.0), pascals(1.0e6), &[1.0], "liquid").unwrap();
    assert_eq!(reduced.z_factor, statoil.z_factor);
    assert_eq!(reduced.h_res.value, statoil.h_res.value);
    assert_eq!(reduced.s_res.value, statoil.s_res.value);

    let gases = names(&["methane", "ethane"]);
    let reduced = srk_cpa_statoil_anderson_reduced_phase(
        &gases,
        kelvins(300.0),
        pascals(5.0e6),
        &[0.9, 0.1],
        "vapour",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &gases,
        kelvins(300.0),
        pascals(5.0e6),
        &[0.9, 0.1],
        "vapour",
    )
    .unwrap();
    assert_eq!(reduced.z_factor, statoil.z_factor);
    assert_eq!(reduced.h_res.value, statoil.h_res.value);
    assert_eq!(reduced.s_res.value, statoil.s_res.value);
}
