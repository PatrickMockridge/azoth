//! The two Twu-Coon mixture builders: the matrix they inherit and the set they attach.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::alpha_term::Alpha;
use azoth_eos::databank::{
    mixture_of, srk_twucoon_param_mixture_of, srk_twucoon_statoil_mixture_of,
};
use azoth_eos::mixture::Component;
use azoth_eos::{Cubic, Mixture};

const NAMES: [&str; 3] = ["methane", "CO2", "n-heptane"];

/// The builders only attach parameters: the cubic, the names and every `kij` are the
/// plain SRK mixture's.
#[test]
fn the_builders_inherit_the_srk_matrix() {
    let (srk, _) = mixture_of(&NAMES, Cubic::Srk, None).expect("the SRK mixture");
    for (label, (special, _)) in [
        (
            "param",
            srk_twucoon_param_mixture_of(&NAMES, None).expect("the param mixture"),
        ),
        (
            "statoil",
            srk_twucoon_statoil_mixture_of(&NAMES, None).expect("the Statoil mixture"),
        ),
    ] {
        assert_eq!(special.cubic(), Cubic::Srk, "{label} cubic");
        for i in 0..NAMES.len() {
            for j in 0..NAMES.len() {
                assert_eq!(special.kij(i, j), srk.kij(i, j), "{label} kij[{i}][{j}]");
            }
        }
    }
}

/// Param attaches the triple to every component; Statoil attaches it to mercury alone and
/// clears every other component.
#[test]
fn the_statoil_builder_is_mercury_only() {
    let mercury = ["mercury", "methane", "n-heptane"];
    let (param, _) = srk_twucoon_param_mixture_of(&mercury, None).expect("the param mixture");
    for (i, component) in param.components().iter().enumerate() {
        assert_eq!(component.alpha_params.len(), 3, "param component {i}");
    }

    let (statoil, _) = srk_twucoon_statoil_mixture_of(&mercury, None).expect("the Statoil mixture");
    assert_eq!(statoil.components()[0].alpha_params.len(), 3, "mercury");
    for (i, component) in statoil.components().iter().enumerate().skip(1) {
        assert!(component.alpha_params.is_empty(), "Statoil component {i}");
    }

    let (no_mercury, _) =
        srk_twucoon_statoil_mixture_of(&NAMES, None).expect("the mercury-free Statoil mixture");
    for (i, component) in no_mercury.components().iter().enumerate() {
        assert!(
            component.alpha_params.is_empty(),
            "mercury-free Statoil component {i}"
        );
    }
}

/// A mercury-free Statoil mixture is plain SRK: every reduced attraction and both
/// derivatives are the SRK mixture's.
#[test]
fn a_mercury_free_statoil_mixture_is_srk() {
    let (srk, _) = mixture_of(&NAMES, Cubic::Srk, None).expect("the SRK mixture");
    let (statoil, _) = srk_twucoon_statoil_mixture_of(&NAMES, None).expect("the Statoil mixture");
    let t = kelvins(300.0);
    let p = pascals(5.0e6);
    let srk_reduced = srk.reduced_parameters(t, p).expect("SRK reduction");
    let statoil_reduced = statoil.reduced_parameters(t, p).expect("Statoil reduction");
    for i in 0..NAMES.len() {
        assert_eq!(srk_reduced.a[i], statoil_reduced.a[i], "a[{i}]");
        assert_eq!(srk_reduced.psi[i], statoil_reduced.psi[i], "psi[{i}]");
        assert_eq!(srk_reduced.psi_t[i], statoil_reduced.psi_t[i], "psi_t[{i}]");
    }
}

/// A zero triple gives `alpha = 1` inside a mixture too: the reduced attraction is the
/// pure cubic's `omega_a Pr/Tr**2` and both logarithmic derivatives are zero.
#[test]
fn a_zero_triple_component_is_alpha_one() {
    let names = ["methane", "methanol"];
    let (param, _) = srk_twucoon_param_mixture_of(&names, None).expect("the param mixture");
    let t = kelvins(350.0);
    let p = pascals(1.0e6);
    let reduced = param.reduced_parameters(t, p).expect("the reduction");
    let methanol = &param.components()[1];
    let tr = t.value / methanol.tc.value;
    let pr = p.value / methanol.pc.value;
    let expected_a = Cubic::Srk.omega_a() * pr / (tr * tr);
    assert!(
        (reduced.a[1] - expected_a).abs() <= 1.0e-14 * expected_a.abs(),
        "a = {} against {}",
        reduced.a[1],
        expected_a
    );
    assert_eq!(reduced.psi[1], 0.0);
    assert_eq!(reduced.psi_t[1], 0.0);
}

fn single_component(params: Vec<f64>, alpha: Alpha) -> Mixture {
    let component = Component::new(kelvins(300.0), pascals(5.0e6), 0.2)
        .expect("a component")
        .with_alpha_params(params);
    Mixture::new(vec![component], vec![0.0])
        .expect("a one-component mixture")
        .with_cubic(Cubic::Srk)
        .with_alpha(alpha)
}

/// The parameter alpha has no fallback: a component without the three values is refused.
#[test]
fn the_param_alpha_refuses_a_missing_set() {
    let mixture = single_component(Vec::new(), Alpha::TwuCoonParam);
    let err = mixture
        .reduced_parameters(kelvins(300.0), pascals(5.0e6))
        .expect_err("term 12 has no fallback");
    assert_eq!(err.field(), Some("alpha_params"), "{err:?}");

    let mixture = single_component(vec![1.0, 2.0], Alpha::TwuCoonParam);
    let err = mixture
        .reduced_parameters(kelvins(300.0), pascals(5.0e6))
        .expect_err("two values are not the triple");
    assert_eq!(err.field(), Some("alpha_params"), "{err:?}");
}

/// The Statoil alpha accepts exactly two shapes - the triple and the empty set - and
/// refuses any other length.
#[test]
fn the_statoil_alpha_refuses_an_ambiguous_set() {
    let mixture = single_component(vec![1.0, 2.0], Alpha::TwuCoonStatoil);
    let err = mixture
        .reduced_parameters(kelvins(300.0), pascals(5.0e6))
        .expect_err("two values select neither branch");
    assert_eq!(err.field(), Some("alpha_params"), "{err:?}");
}
