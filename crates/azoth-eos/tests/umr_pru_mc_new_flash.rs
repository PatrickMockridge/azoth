//! The term-19 UMR-PRU-MC flash against the NeqSim capture.

#![allow(clippy::excessive_precision)]

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{umr_pru_mc_flash, umr_pru_mc_new_flash};

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1.0e-6 * expected.abs().max(1.0e-12),
        "{actual} is not within 1e-6 of {expected}"
    );
}

#[test]
fn nitrogen_ethane_single_gas_phase_matches() {
    let names = ["nitrogen", "ethane"];
    let result = umr_pru_mc_new_flash(&names, kelvins(298.15), pascals(1.0e6), &[0.7, 0.3])
        .expect("the state flashes");
    assert_eq!(result.phase_count, 1);
    assert_eq!(result.phase_fractions.len(), 1);
    close(result.phase_fractions[0], 1.0);
    close(result.z_factor[0], 0.9821206234400164);
    close(result.ln_phi[0][0], 0.0005613394710182373);
    close(result.ln_phi[0][1], -0.06173462594524477);
    close(result.x[0][0], 0.7);
    close(result.x[0][1], 0.3);
}

#[test]
fn methane_ethane_single_gas_phase_matches() {
    let names = ["methane", "ethane"];
    let result = umr_pru_mc_new_flash(&names, kelvins(250.0), pascals(3.0e6), &[0.6, 0.4])
        .expect("the state flashes");
    assert_eq!(result.phase_count, 1);
    close(result.z_factor[0], 0.7718711511211285);
    close(result.ln_phi[0][0], -0.08447647416544987);
    close(result.ln_phi[0][1], -0.4081293999402153);
}

#[test]
fn methane_ethane_two_phases_match() {
    let names = ["methane", "ethane"];
    let result = umr_pru_mc_new_flash(&names, kelvins(220.0), pascals(2.0e6), &[0.6, 0.4])
        .expect("the state flashes");
    assert_eq!(result.phase_count, 2);
    let gas = (0..2)
        .find(|&p| (result.z_factor[p] - 0.8193332546226557).abs() < 1.0e-6)
        .expect("the captured gas phase");
    let oil = 1 - gas;
    close(result.phase_fractions[gas], 0.746860434752296);
    close(result.phase_fractions[oil], 0.253139565247704);
    close(result.z_factor[oil], 0.06714337932006986);
    close(result.x[gas][0], 0.7285638067532403);
    close(result.x[gas][1], 0.2714361932467597);
    close(result.x[oil][0], 0.2206866338227751);
    close(result.x[oil][1], 0.7793133661772249);
}

#[test]
fn water_methane_splits_into_two_phases_and_differs_from_term_13() {
    let names = ["water", "methane"];
    let z = [0.1, 0.9];
    let term19 = umr_pru_mc_new_flash(&names, kelvins(298.15), pascals(5.0e6), &z)
        .expect("the term-19 flash");
    assert_eq!(term19.phase_count, 2);
    let gas = (0..2)
        .find(|&p| (term19.z_factor[p] - 0.908814739468824).abs() < 1.0e-6)
        .expect("the captured gas phase");
    let aqueous = 1 - gas;
    close(term19.phase_fractions[gas], 0.9008736844980103);
    close(term19.phase_fractions[aqueous], 0.09912631550198969);
    close(term19.z_factor[aqueous], 0.037154226757045605);
    close(term19.x[gas][0], 0.001098687398553122);
    close(term19.x[gas][1], 0.9989013126014469);
    close(term19.x[aqueous][0], 0.9988288269744732);
    close(term19.x[aqueous][1], 0.0011711730255268486);

    let term13 = umr_pru_mc_flash(&names, &[], kelvins(298.15), pascals(5.0e6), &z)
        .expect("the term-13 flash");
    assert_eq!(term13.phase_count, 2);
    let max_term13_z = term13.z_factor.iter().cloned().fold(f64::MIN, f64::max);
    assert!((term19.z_factor[gas] - max_term13_z).abs() > 1.0e-3);
}

#[test]
fn a_glycol_is_refused_because_the_group_override_is_not_vendored() {
    let err = umr_pru_mc_new_flash(
        &["TEG", "water"],
        kelvins(320.0),
        pascals(1.0e5),
        &[0.5, 0.5],
    )
    .expect_err("a glycol should be refused");
    assert!(
        matches!(err, azoth_core::AzothError::InvalidInput { .. }),
        "{err:?}"
    );
}
