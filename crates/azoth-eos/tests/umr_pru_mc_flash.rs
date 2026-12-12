//! The UMR-PRU-MC multiphase flash against the NeqSim capture.
//!
//! Values are `validation/neqsim/captures/umr_pru_mc_probe.tsv`. The phase order is the
//! solver's and is not promised, so the fractions are compared as a sorted multiset.

#![allow(clippy::excessive_precision)] // the literals are the capture's digits, kept verbatim

use azoth_core::units::{kelvins, pascals};
use azoth_eos::umr_pru_mc_flash;

const CONDENSATE_NAMES: &[&str] = &[
    "nitrogen",
    "CO2",
    "methane",
    "ethane",
    "propane",
    "i-butane",
    "n-butane",
    "i-pentane",
    "n-pentane",
    "n-hexane",
    "n-heptane",
    "n-octane",
    "n-nonane",
    "nC10",
    "nC13",
    "nC17",
    "nC20",
];
const CONDENSATE_MOLES: &[f64] = &[
    0.005, 0.02, 0.55, 0.07, 0.04, 0.01, 0.02, 0.01, 0.01, 0.015, 0.02, 0.02, 0.01, 0.015, 0.01,
    0.008, 0.007,
];
const GAS_NAMES: &[&str] = &[
    "nitrogen",
    "CO2",
    "methane",
    "ethane",
    "propane",
    "i-butane",
    "n-butane",
    "i-pentane",
    "n-pentane",
    "n-hexane",
    "benzene",
    "c-hexane",
    "toluene",
    "n-heptane",
];
const GAS_MOLES: &[f64] = &[
    0.01, 0.02, 0.85, 0.07, 0.03, 0.005, 0.008, 0.002, 0.002, 0.001, 0.0005, 0.0005, 0.0005, 0.0005,
];

fn feed<'a>(
    names: &[&'a str],
    moles: &[f64],
    extra_names: &[&'a str],
    extra_moles: &[f64],
    mercury_fraction: f64,
) -> (Vec<&'a str>, Vec<f64>) {
    let mut all_names = names.to_vec();
    all_names.extend(extra_names);
    let other: f64 = moles.iter().sum::<f64>() + extra_moles.iter().sum::<f64>();
    let mercury = other * mercury_fraction / (1.0 - mercury_fraction);
    let total = other + mercury;
    let mut z: Vec<f64> = moles.iter().map(|moles| moles / total).collect();
    z.extend(extra_moles.iter().map(|moles| moles / total));
    z.push(mercury / total);
    all_names.push("mercury");
    (all_names, z)
}

fn check(actual: &[f64], expected: &[f64]) {
    let mut actual = actual.to_vec();
    let mut expected = expected.to_vec();
    actual.sort_by(f64::total_cmp);
    expected.sort_by(f64::total_cmp);
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(&expected) {
        assert!(
            (actual - expected).abs() <= 1.0e-6 * expected.abs().max(f64::MIN_POSITIVE),
            "{actual} is not within 1e-6 of {expected}"
        );
    }
}

#[test]
fn dry_condensate_matches_the_capture() {
    let (names, z) = feed(CONDENSATE_NAMES, CONDENSATE_MOLES, &[], &[], 2.0e-9);
    let result = umr_pru_mc_flash(&names, &[], kelvins(243.15), pascals(2.1e6), &z)
        .expect("the state flashes");
    assert_eq!(result.phase_count, 2);
    check(
        &result.phase_fractions,
        &[0.7057926104488853, 0.2942073893912517],
    );
}

#[test]
fn wet_condensate_matches_the_capture() {
    let (names, z) = feed(
        CONDENSATE_NAMES,
        CONDENSATE_MOLES,
        &["water"],
        &[0.15],
        2.0e-9,
    );
    let result = umr_pru_mc_flash(&names, &[], kelvins(278.15), pascals(7.0e6), &z)
        .expect("the state flashes");
    assert_eq!(result.phase_count, 3);
    check(
        &result.phase_fractions,
        &[0.5411958747089292, 0.30760031257897363, 0.1512038127120969],
    );
}

#[test]
fn sour_wet_gas_matches_the_capture() {
    let (names, z) = feed(
        GAS_NAMES,
        GAS_MOLES,
        &["H2S", "water"],
        &[0.01, 0.02],
        5.0e-9,
    );
    let result = umr_pru_mc_flash(&names, &[], kelvins(303.15), pascals(6.0e6), &z)
        .expect("the state flashes");
    assert_eq!(result.phase_count, 2);
    check(
        &result.phase_fractions,
        &[0.9815234131582758, 0.018476586841724707],
    );
}

#[test]
fn liquid_mercury_feed_matches_the_capture() {
    let (names, z) = feed(
        CONDENSATE_NAMES,
        CONDENSATE_MOLES,
        &["water"],
        &[0.15],
        0.01,
    );
    let result = umr_pru_mc_flash(&names, &[], kelvins(293.15), pascals(2.1e6), &z)
        .expect("the state flashes");
    assert_eq!(result.phase_count, 3);
    check(
        &result.phase_fractions,
        &[0.6606201085682749, 0.180578220469458, 0.1588016709622671],
    );
}

#[test]
fn a_mercury_free_fluid_is_plain_umr_pru_mc() {
    let names = ["methane", "propane"];
    let z = [0.9, 0.1];
    let result = umr_pru_mc_flash(&names, &[], kelvins(293.15), pascals(5.0e6), &z)
        .expect("the state flashes");
    assert!(result.phase_count >= 1);
    let sum: f64 = result.phase_fractions.iter().sum();
    assert!((sum - 1.0).abs() < 1.0e-9);
}
