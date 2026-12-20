use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_cpa_statoil_anderson_phase::srk_cpa_statoil_anderson_phase;
use azoth_eos::srk_cpa_statoil_phase::srk_cpa_statoil_phase;

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1.0e-300)
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn anderson_matches_the_capture() {
    let liquid = srk_cpa_statoil_anderson_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    assert!(relative(liquid.z_factor, 0.0009409128237829593) < 2.0e-5);
    assert!(relative(liquid.h_res.value, -39247.98534242296) < 2.0e-5);
    assert!(relative(liquid.s_res.value, -109.47322094548426) < 2.0e-5);

    let gas = srk_cpa_statoil_anderson_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "vapour",
    )
    .unwrap();
    assert!(relative(gas.z_factor, 0.9496301438835592) < 2.0e-5);
    assert!(relative(gas.h_res.value, -1133.5349614330473) < 2.0e-5);
    assert!(relative(gas.s_res.value, -2.7612028030693194) < 2.0e-5);
}

#[test]
fn anderson_equals_the_statoil_model_on_the_same_equation_of_state() {
    let components = names(&["water", "methanol"]);
    let anderson = srk_cpa_statoil_anderson_phase(
        &components,
        kelvins(340.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "vapour",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &components,
        kelvins(340.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "vapour",
    )
    .unwrap();
    assert!(relative(anderson.z_factor, statoil.z_factor) < 1.0e-10);
    for (a, b) in anderson.ln_phi.iter().zip(&statoil.ln_phi) {
        assert!(relative(*a, *b) < 1.0e-10);
    }
}

#[test]
fn a_mixture_with_no_sites_takes_the_cubic_path() {
    let gas = srk_cpa_statoil_anderson_phase(
        &names(&["methane", "ethane"]),
        kelvins(300.0),
        pascals(5.0e6),
        &[0.9, 0.1],
        "vapour",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &names(&["methane", "ethane"]),
        kelvins(300.0),
        pascals(5.0e6),
        &[0.9, 0.1],
        "vapour",
    )
    .unwrap();
    assert_eq!(gas.z_factor, statoil.z_factor);
    assert_eq!(gas.h_res.value, statoil.h_res.value);
    assert_eq!(gas.s_res.value, statoil.s_res.value);
}
