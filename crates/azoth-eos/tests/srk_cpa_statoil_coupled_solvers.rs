use azoth_core::units::{kelvins, pascals};
use azoth_eos::srk_cpa_statoil_anderson_phase::srk_cpa_statoil_anderson_phase;
use azoth_eos::srk_cpa_statoil_broyden_implicit_phase::srk_cpa_statoil_broyden_implicit_phase;
use azoth_eos::srk_cpa_statoil_fully_implicit_phase::srk_cpa_statoil_fully_implicit_phase;
use azoth_eos::srk_cpa_statoil_fully_implicit_reduced_phase::srk_cpa_statoil_fully_implicit_reduced_phase;
use azoth_eos::srk_cpa_statoil_phase::srk_cpa_statoil_phase;
use azoth_eos::srk_cpa_statoil_reduced_phase::srk_cpa_statoil_reduced_phase;

fn relative(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1.0e-300)
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn standard(
    components: &[String],
    t: f64,
    p: f64,
    z: &[f64],
    phase: &str,
) -> azoth_eos::results::SrkCpaStatoilPhaseResult {
    srk_cpa_statoil_phase(components, kelvins(t), pascals(p), z, phase).unwrap()
}

#[test]
fn all_four_coupled_solvers_match_the_capture_at_water_methanol_liquid() {
    let components = names(&["water", "methanol"]);
    let (t, p, z) = (kelvins(356.0), pascals(1.0e5), [0.6, 0.4]);
    let expected = standard(&components, 356.0, 1.0e5, &z, "liquid");
    let fi = srk_cpa_statoil_fully_implicit_phase(&components, t, p, &z, "liquid").unwrap();
    let bi = srk_cpa_statoil_broyden_implicit_phase(&components, t, p, &z, "liquid").unwrap();
    let fir =
        srk_cpa_statoil_fully_implicit_reduced_phase(&components, t, p, &z, "liquid").unwrap();
    let r = srk_cpa_statoil_reduced_phase(&components, t, p, &z, "liquid").unwrap();
    for (label, z_factor, h_res, s_res) in [
        (
            "fully implicit",
            fi.z_factor,
            fi.h_res.value,
            fi.s_res.value,
        ),
        (
            "broyden implicit",
            bi.z_factor,
            bi.h_res.value,
            bi.s_res.value,
        ),
        (
            "fully implicit reduced",
            fir.z_factor,
            fir.h_res.value,
            fir.s_res.value,
        ),
        ("reduced", r.z_factor, r.h_res.value, r.s_res.value),
    ] {
        assert!(
            relative(z_factor, expected.z_factor) < 1.0e-9,
            "{label}: Z {z_factor} against {}",
            expected.z_factor
        );
        assert!(
            relative(h_res, expected.h_res.value) < 1.0e-9,
            "{label}: h_res {h_res}"
        );
        assert!(
            relative(s_res, expected.s_res.value) < 1.0e-9,
            "{label}: s_res {s_res}"
        );
    }
}

#[test]
fn all_four_coupled_solvers_match_the_statoil_and_underlying_models() {
    let components = names(&["water", "MEG"]);
    let (t, p, z) = (kelvins(300.0), pascals(2.0e6), [0.5, 0.5]);
    let statoil = standard(&components, 300.0, 2.0e6, &z, "liquid");
    let anderson = srk_cpa_statoil_anderson_phase(&components, t, p, &z, "liquid").unwrap();
    let fi = srk_cpa_statoil_fully_implicit_phase(&components, t, p, &z, "liquid").unwrap();
    let bi = srk_cpa_statoil_broyden_implicit_phase(&components, t, p, &z, "liquid").unwrap();
    let fir =
        srk_cpa_statoil_fully_implicit_reduced_phase(&components, t, p, &z, "liquid").unwrap();
    let r = srk_cpa_statoil_reduced_phase(&components, t, p, &z, "liquid").unwrap();
    for (label, z_factor, h_res, s_res, ln_phi) in [
        (
            "fully implicit",
            fi.z_factor,
            fi.h_res.value,
            fi.s_res.value,
            fi.ln_phi,
        ),
        (
            "broyden implicit",
            bi.z_factor,
            bi.h_res.value,
            bi.s_res.value,
            bi.ln_phi,
        ),
        (
            "fully implicit reduced",
            fir.z_factor,
            fir.h_res.value,
            fir.s_res.value,
            fir.ln_phi,
        ),
        (
            "reduced",
            r.z_factor,
            r.h_res.value,
            r.s_res.value,
            r.ln_phi,
        ),
    ] {
        assert!(relative(z_factor, statoil.z_factor) < 1.0e-9, "{label}");
        assert!(relative(h_res, statoil.h_res.value) < 1.0e-9, "{label}");
        assert!(relative(s_res, statoil.s_res.value) < 1.0e-9, "{label}");
        assert!(relative(z_factor, anderson.z_factor) < 1.0e-9, "{label}");
        for ((actual, expected), expected_anderson) in
            ln_phi.iter().zip(&statoil.ln_phi).zip(&anderson.ln_phi)
        {
            assert!(relative(*actual, *expected) < 1.0e-9, "{label}: ln phi");
            assert!(
                relative(*actual, *expected_anderson) < 1.0e-9,
                "{label}: ln phi"
            );
        }
    }
}

#[test]
fn guards_take_the_parent_or_cubic_path() {
    let methanol = names(&["methanol"]);
    let statoil = standard(&methanol, 300.0, 1.0e6, &[1.0], "liquid");
    for (label, z_factor) in [
        (
            "fully implicit",
            srk_cpa_statoil_fully_implicit_phase(
                &methanol,
                kelvins(300.0),
                pascals(1.0e6),
                &[1.0],
                "liquid",
            )
            .unwrap()
            .z_factor,
        ),
        (
            "broyden implicit",
            srk_cpa_statoil_broyden_implicit_phase(
                &methanol,
                kelvins(300.0),
                pascals(1.0e6),
                &[1.0],
                "liquid",
            )
            .unwrap()
            .z_factor,
        ),
    ] {
        assert!(relative(z_factor, statoil.z_factor) < 1.0e-9, "{label}");
    }
    for (label, z_factor) in [
        (
            "fully implicit reduced",
            srk_cpa_statoil_fully_implicit_reduced_phase(
                &methanol,
                kelvins(300.0),
                pascals(1.0e6),
                &[1.0],
                "liquid",
            )
            .unwrap()
            .z_factor,
        ),
        (
            "reduced",
            srk_cpa_statoil_reduced_phase(
                &methanol,
                kelvins(300.0),
                pascals(1.0e6),
                &[1.0],
                "liquid",
            )
            .unwrap()
            .z_factor,
        ),
    ] {
        assert_eq!(z_factor, statoil.z_factor, "{label}");
    }

    let gases = names(&["methane", "ethane"]);
    let statoil_gas = standard(&gases, 300.0, 5.0e6, &[0.9, 0.1], "vapour");
    for z_factor in [
        srk_cpa_statoil_fully_implicit_phase(
            &gases,
            kelvins(300.0),
            pascals(5.0e6),
            &[0.9, 0.1],
            "vapour",
        )
        .unwrap()
        .z_factor,
        srk_cpa_statoil_broyden_implicit_phase(
            &gases,
            kelvins(300.0),
            pascals(5.0e6),
            &[0.9, 0.1],
            "vapour",
        )
        .unwrap()
        .z_factor,
        srk_cpa_statoil_fully_implicit_reduced_phase(
            &gases,
            kelvins(300.0),
            pascals(5.0e6),
            &[0.9, 0.1],
            "vapour",
        )
        .unwrap()
        .z_factor,
        srk_cpa_statoil_reduced_phase(
            &gases,
            kelvins(300.0),
            pascals(5.0e6),
            &[0.9, 0.1],
            "vapour",
        )
        .unwrap()
        .z_factor,
    ] {
        assert_eq!(z_factor, statoil_gas.z_factor);
    }
}
