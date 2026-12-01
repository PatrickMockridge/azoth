//! `eos.cubic_component_constants` against the capture and the worked example.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::cubic_component_constants;

#[test]
fn methane_srk_and_rk_agree() {
    let srk = cubic_component_constants(kelvins(190.56), pascals(4.599e6), "srk").unwrap();
    let rk = cubic_component_constants(kelvins(190.56), pascals(4.599e6), "rk").unwrap();
    assert!((srk.a - 0.23333744208000864).abs() < 1e-12);
    assert!((srk.b.value - 2.9848512326409168e-05).abs() < 1e-15);
    assert!((srk.a - rk.a).abs() < 1e-15);
    assert!((srk.b.value - rk.b.value).abs() < 1e-18);
}

#[test]
fn a_cubic_that_is_not_one_is_refused() {
    assert!(cubic_component_constants(kelvins(190.56), pascals(4.599e6), "tst").is_err());
    assert!(cubic_component_constants(kelvins(0.0), pascals(4.599e6), "srk").is_err());
}
