//! `AttractiveTermCPAstatoil`'s TEG alpha term and the directional CPA path.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::alpha_term::{AlphaTerm, CpaAlpha, CpaStatoil};
use azoth_eos::databank;
use azoth_eos::{Cubic, RootSide};

const P0: f64 = 0.903_477_158_616_734;
const P1: f64 = 1.514_853_438;
const P2: f64 = -1.864_303_998_26;

fn close(got: f64, want: f64, what: &str) {
    let scale = want.abs().max(1.0);
    assert!(
        (got - want).abs() <= 1.0e-9 * scale,
        "{what}: got {got:.17e}, want {want:.17e}"
    );
}

#[test]
fn teg_alpha_derivatives_match_centered_differences() {
    let term = CpaStatoil {
        p0: P0,
        p1: P1,
        p2: P2,
    };
    let h: f64 = 1.0e-6;
    for tr in [0.5, 0.7, 1.0, 1.3, 1.8] {
        let up = tr * h.exp();
        let down = tr * (-h).exp();
        let psi_numeric = (term.alpha(up).ln() - term.alpha(down).ln()) / (2.0 * h);
        close(term.psi(tr), psi_numeric, &format!("psi at Tr={tr}"));
        let psi_t_numeric = (term.psi(up) - term.psi(down)) / (2.0 * h);
        close(term.psi_t(tr), psi_t_numeric, &format!("psi_t at Tr={tr}"));
    }
}

#[test]
fn the_statoil_mixture_reads_the_cpa_statoil_alpha() {
    let (mixture, _) =
        databank::associating_mixture_of(&["water", "TEG", "methane"], Cubic::Srk, None)
            .expect("the associating mixture");
    let mixture = mixture.with_cpa_alpha(CpaAlpha::Statoil);
    let reduced = mixture
        .reduced_parameters(kelvins(320.0), pascals(5.0e6))
        .expect("reduced parameters");
    let teg = mixture.index_of("TEG").expect("TEG is present");
    let t_c = mixture.components()[teg].tc.value;
    let term = CpaStatoil {
        p0: P0,
        p1: P1,
        p2: P2,
    };
    close(reduced.psi[teg], term.psi(320.0 / t_c), "TEG psi");
    close(reduced.psi_t[teg], term.psi_t(320.0 / t_c), "TEG psi_t");
}

#[test]
fn the_base_cpa_mixture_keeps_the_fitted_teg_alpha() {
    let (mixture, _) =
        databank::associating_mixture_of(&["water", "TEG", "methane"], Cubic::Srk, None)
            .expect("the associating mixture");
    let reduced = mixture
        .reduced_parameters(kelvins(320.0), pascals(5.0e6))
        .expect("reduced parameters");
    let teg = mixture.index_of("TEG").expect("TEG is present");
    let t_c = mixture.components()[teg].tc.value;
    let term = CpaStatoil {
        p0: P0,
        p1: P1,
        p2: P2,
    };
    assert!((reduced.psi[teg] - term.psi(320.0 / t_c)).abs() > 1.0e-3);
}

#[test]
fn the_directional_cpa_rule_refuses_the_derivative_surface() {
    let (mixture, _) =
        databank::associating_mixture_of(&["water", "TEG", "methane"], Cubic::Srk, None)
            .expect("the associating mixture");
    let reduced = mixture
        .reduced_parameters(kelvins(320.0), pascals(5.0e6))
        .expect("reduced parameters");
    let state = mixture
        .phase_state(&reduced, &[0.2, 0.5, 0.3], RootSide::Liquid)
        .expect("a liquid state");
    let error = mixture
        .phase_derivatives(&reduced, &[0.2, 0.5, 0.3], state.z)
        .expect_err("the directional rule refuses derivatives");
    assert!(error.to_string().contains("directional CPA"), "{error}");
}
