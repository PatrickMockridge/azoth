use azoth_core::units::{kelvins, pascals};
use azoth_eos::alpha_term::cpa_statoil_named;
use azoth_eos::srk_cpa_simplified_phase::srk_cpa_simplified_phase;
use azoth_eos::srk_cpa_statoil_phase::srk_cpa_statoil_phase;

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1.0e-300)
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

struct Case {
    components: &'static [&'static str],
    t: f64,
    p: f64,
    z: &'static [f64],
    phase: &'static str,
    z_factor: f64,
    ln_phi: &'static [f64],
    h_res: f64,
    s_res: f64,
}

#[test]
fn simplified_cpa_matches_the_capture() {
    let cases = [
        Case {
            components: &["water", "methanol"],
            t: 356.0,
            p: 1.0e5,
            z: &[0.6, 0.4],
            phase: "liquid",
            z_factor: 0.000940912823782939,
            ln_phi: &[-0.623819709245381, 0.703023922940054],
            h_res: -39247.9853424262,
            s_res: -109.473220945494,
        },
        Case {
            components: &["water", "methanol"],
            t: 356.0,
            p: 1.0e5,
            z: &[0.6, 0.4],
            phase: "vapour",
            z_factor: 0.949630143883559,
            ln_phi: &[-0.0384974985867460, -0.0694069468070723],
            h_res: -1133.53496143305,
            s_res: -2.76120280306932,
        },
        Case {
            components: &["water"],
            t: 300.0,
            p: 1.0e6,
            z: &[1.0],
            phase: "liquid",
            z_factor: 0.00719341428437315,
            ln_phi: &[-5.63885437636721],
            h_res: -43359.0516840495,
            s_res: -97.6461312804423,
        },
        Case {
            components: &["TEG"],
            t: 300.0,
            p: 1.0e5,
            z: &[1.0],
            phase: "liquid",
            z_factor: 0.00568153435822363,
            ln_phi: &[-14.1416929852342],
            h_res: -86347.6112181270,
            s_res: -170.244800371525,
        },
        Case {
            components: &["methane", "n-butane"],
            t: 350.0,
            p: 3.0e6,
            z: &[0.6, 0.4],
            phase: "vapour",
            z_factor: 0.851820277970278,
            ln_phi: &[0.0266748082869016, -0.398731389859939],
            h_res: -1473.29637778806,
            s_res: -3.01639542013901,
        },
    ];
    for case in cases {
        let state = srk_cpa_simplified_phase(
            &names(case.components),
            kelvins(case.t),
            pascals(case.p),
            case.z,
            case.phase,
        )
        .unwrap();
        assert!(relative(state.z_factor, case.z_factor) < 2.0e-5);
        for (i, expected) in case.ln_phi.iter().enumerate() {
            assert!(relative(state.ln_phi[i], *expected) < 2.0e-5);
        }
        assert!(relative(state.h_res.value, case.h_res) < 2.0e-5);
        assert!(relative(state.s_res.value, case.s_res) < 2.0e-5);
    }
}

#[test]
fn statoil_matches_the_capture() {
    let teg = srk_cpa_statoil_phase(
        &names(&["TEG"]),
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    assert!(relative(teg.z_factor, 0.00567431323121966) < 2.0e-5);
    assert!(relative(teg.ln_phi[0], -14.4839616394707) < 2.0e-5);
    assert!(relative(teg.h_res.value, -88955.0702051889) < 2.0e-5);
    assert!(relative(teg.s_res.value, -176.090550574730) < 2.0e-5);

    let mixture = srk_cpa_statoil_phase(
        &names(&["water", "methanol"]),
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    assert!(relative(mixture.z_factor, 0.000940912823782939) < 2.0e-5);
    assert!(relative(mixture.ln_phi[0], -0.623819709245381) < 2.0e-5);
    assert!(relative(mixture.ln_phi[1], 0.703023922940054) < 2.0e-5);
}

#[test]
fn statoil_without_named_exception_equals_simplified() {
    let components = names(&["water", "methanol"]);
    let simplified = srk_cpa_simplified_phase(
        &components,
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &components,
        kelvins(356.0),
        pascals(1.0e5),
        &[0.6, 0.4],
        "liquid",
    )
    .unwrap();
    assert_eq!(simplified.z_factor, statoil.z_factor);
    assert_eq!(simplified.ln_phi, statoil.ln_phi);
    assert_eq!(simplified.h_res, statoil.h_res);
    assert_eq!(simplified.s_res, statoil.s_res);
}

#[test]
fn named_exception_changes_teg_only_in_the_statoil_system() {
    let components = names(&["TEG"]);
    let simplified = srk_cpa_simplified_phase(
        &components,
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    let statoil = srk_cpa_statoil_phase(
        &components,
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    assert!(relative(simplified.z_factor, statoil.z_factor) > 1.0e-4);
    assert!(relative(simplified.h_res.value, statoil.h_res.value) > 1.0e-2);
}

#[test]
fn base_srk_cpa_no_longer_takes_the_statoil_teg_exception() {
    let base = azoth_eos::srk_cpa_phase::srk_cpa_phase(
        &names(&["TEG"]),
        kelvins(300.0),
        pascals(1.0e5),
        &[1.0],
        "liquid",
    )
    .unwrap();
    assert!(relative(base.z_factor, 0.00568143260009275) < 2.0e-5);
    assert!(relative(base.ln_phi[0], -14.2817571070231) < 2.0e-5);
}

#[test]
fn the_four_named_statoil_terms_carry_the_source_coefficients() {
    let teg = cpa_statoil_named("TEG", 0.42).unwrap();
    assert_eq!(teg.p0, 0.903_477_158_616_734);
    assert_eq!(teg.p1, 1.514_853_438);
    assert_eq!(teg.p2, -1.864_303_998_26);

    let water_g = cpa_statoil_named("waterG", 0.42).unwrap();
    assert_eq!(water_g.p0, 0.42);
    assert_eq!(water_g.p1, -1.060_651_083_7);
    assert_eq!(water_g.p2, 2.207_193_651_0);

    let meg2 = cpa_statoil_named("MEG2", 0.42).unwrap();
    assert_eq!(meg2.p0, 0.42);
    assert_eq!(meg2.p1, -1.005_318_015_0);
    assert_eq!(meg2.p2, 1.273_606_363_9);

    let teg2 = cpa_statoil_named("TEG2", 0.42).unwrap();
    assert_eq!(teg2.p0, 0.42);
    assert_eq!(teg2.p1, 1.864_964_547_0);
    assert_eq!(teg2.p2, -4.672_039_749_6);

    assert!(cpa_statoil_named("water", 0.42).is_none());
}
