//! The Twu-Coon parameter alpha term's analytic derivatives against finite differences.

use azoth_eos::alpha_term::{AlphaTerm, TwuCoonParam};
use azoth_eos::twucoon_param_alpha;

const TRIPLES: [(&str, [f64; 3]); 4] = [
    ("methane", [0.122841598, 0.914470789, 2.741978611]),
    ("mercury", [0.09245, 0.9784, 2.244]),
    ("water", [0.168272437, 0.908482584, 5.240427372]),
    ("n-heptane", [0.423359, 0.83515, 1.98292]),
];

const TRS: [f64; 6] = [0.3, 0.5, 0.8, 1.0, 1.5, 3.0];

fn close(got: f64, want: f64, context: &str) {
    let scale = want.abs().max(1.0);
    assert!(
        (got - want).abs() <= 1.0e-8 * scale,
        "{context}: got {got:.17e}, want {want:.17e}"
    );
}

/// `psi` is `d ln alpha / d ln Tr`, and `psi_t` is `d psi / d ln Tr`.
#[test]
fn the_derivatives_match_centered_differences() {
    let h: f64 = 1.0e-6;
    for (name, [a, b, c]) in TRIPLES {
        let term = TwuCoonParam { a, b, c };
        for tr in TRS {
            let up = tr * h.exp();
            let down = tr * (-h).exp();
            let psi_numeric = (term.alpha(up).ln() - term.alpha(down).ln()) / (2.0 * h);
            close(
                term.psi(tr),
                psi_numeric,
                &format!("{name} psi at Tr = {tr}"),
            );

            let psi_t_numeric = (term.psi(up) - term.psi(down)) / (2.0 * h);
            close(
                term.psi_t(tr),
                psi_t_numeric,
                &format!("{name} psi_t at Tr = {tr}"),
            );
        }
    }
}

/// The term and the registered scalar calculation are the same expression.
#[test]
fn the_term_agrees_with_the_registered_calculation() {
    for (name, [a, b, c]) in TRIPLES {
        let term = TwuCoonParam { a, b, c };
        for tr in TRS {
            let scalar = twucoon_param_alpha(a, b, c, tr).expect("the scalar calculation");
            close(
                term.alpha(tr),
                scalar.alpha,
                &format!("{name} alpha at Tr = {tr}"),
            );
        }
    }
}

/// A zero triple is `alpha = 1` with zero derivatives, not an error and not Soave.
#[test]
fn a_zero_triple_is_alpha_one() {
    let term = TwuCoonParam {
        a: 0.0,
        b: 0.0,
        c: 0.0,
    };
    for tr in TRS {
        close(term.alpha(tr), 1.0, &format!("alpha at Tr = {tr}"));
        close(term.psi(tr), 0.0, &format!("psi at Tr = {tr}"));
        close(term.psi_t(tr), 0.0, &format!("psi_t at Tr = {tr}"));
    }
}
