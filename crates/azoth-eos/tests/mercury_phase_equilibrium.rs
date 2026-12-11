//! The mercury phase equilibrium against the NeqSim capture.
//!
//! Values are `validation/neqsim/captures/mercury_phase_equilibrium_probe.tsv`, recorded
//! from NeqSim at 588eeac. The phase order is the solver's and is not promised, so every
//! phase is found by its label rather than by index.

#![allow(clippy::excessive_precision)] // the literals are the capture's digits, kept verbatim

use azoth_core::units::{kelvins, pascals};
use azoth_eos::mercury_phase_equilibrium;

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

fn light_gas(mercury_moles: f64) -> (Vec<&'static str>, Vec<f64>) {
    let total = 1.0 + mercury_moles;
    (
        vec!["methane", "propane", "mercury"],
        vec![0.9 / total, 0.1 / total, mercury_moles / total],
    )
}

fn close(actual: f64, expected: f64, relative: f64) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs().max(f64::MIN_POSITIVE),
        "{actual} is not within {relative} of {expected}"
    );
}

fn phase_of(result: &azoth_eos::MercuryPhaseEquilibriumResult, kind: &str) -> usize {
    result
        .phase_kinds
        .iter()
        .position(|candidate| candidate == kind)
        .unwrap_or_else(|| panic!("no {kind} phase in {:?}", result.phase_kinds))
}

#[test]
fn dry_condensate_matches_the_capture() {
    let (names, z) = feed(CONDENSATE_NAMES, CONDENSATE_MOLES, &[], &[], 2.0e-9);
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(243.15),
        pascals(2.1e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.phase_count, 2);
    assert_eq!(result.free_mercury_state, "none");
    let gas = phase_of(&result, "gas");
    let oil = phase_of(&result, "oil");
    close(result.phase_fractions[gas], 0.7057926107021370, 1.0e-6);
    close(result.phase_fractions[oil], 0.2942073892978631, 1.0e-6);
    close(
        result.phase_mercury_mole_fractions[gas],
        1.5618626769053177e-10,
        1.0e-6,
    );
    close(
        result.phase_mercury_mole_fractions[oil],
        6.4232407312409560e-9,
        1.0e-6,
    );
    close(result.saturation_ratio, 0.2642326507453737, 1.0e-6);
    close(
        result.pure_mercury_fugacity.value,
        9.32479663148338e-4,
        1.0e-6,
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
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(278.15),
        pascals(7.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.phase_count, 3);
    let gas = phase_of(&result, "gas");
    let oil = phase_of(&result, "oil");
    let aqueous = phase_of(&result, "aqueous");
    close(result.phase_fractions[gas], 0.5411958747089292, 1.0e-6);
    close(result.phase_fractions[oil], 0.30760031257897363, 1.0e-6);
    close(result.phase_fractions[aqueous], 0.1512038127120969, 1.0e-6);
    close(
        result.phase_mercury_mole_fractions[oil],
        6.0822207256681195e-9,
        1.0e-6,
    );
    close(
        result.pure_mercury_fugacity.value,
        4.4472571023273007e-2,
        1.0e-6,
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
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(303.15),
        pascals(6.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.phase_count, 2);
    let gas = phase_of(&result, "gas");
    let aqueous = phase_of(&result, "aqueous");
    close(result.phase_fractions[gas], 0.9815234131582758, 1.0e-6);
    close(
        result.phase_fractions[aqueous],
        0.018476586841724707,
        1.0e-6,
    );
    close(
        result.phase_mercury_mole_fractions[gas],
        5.086778224831641e-9,
        1.0e-6,
    );
    close(
        result.phase_mercury_mole_fractions[aqueous],
        3.9011938978807624e-10,
        1.0e-6,
    );
    close(
        result.pure_mercury_fugacity.value,
        3.978969314369613e-1,
        1.0e-6,
    );
}

#[test]
fn liquid_mercury_matches_the_capture() {
    let (names, z) = feed(
        CONDENSATE_NAMES,
        CONDENSATE_MOLES,
        &["water"],
        &[0.15],
        0.01,
    );
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(293.15),
        pascals(2.1e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.free_mercury_state, "liquid");
    close(result.free_mercury_fraction, 0.00999971561017252, 1.0e-6);
    let gas = phase_of(&result, "gas");
    close(result.phase_mercury_ug_sm3[gas], 888.2918825205356, 1.0e-6);
    close(
        result.dissolved_mercury_moles + result.free_mercury_moles,
        result.feed_mercury_moles,
        1.0e-12,
    );
}

#[test]
fn liquid_mercury_from_gas_matches_the_capture() {
    let (names, z) = feed(GAS_NAMES, GAS_MOLES, &[], &[], 1.0e-7);
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(253.15),
        pascals(7.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.free_mercury_state, "liquid");
    close(result.free_mercury_fraction, 9.805175315785603e-8, 1.0e-6);
    close(result.saturation_ratio, 51.328267957536845, 1.0e-6);
    let gas = phase_of(&result, "gas");
    let oil = phase_of(&result, "oil");
    close(result.phase_fractions[gas], 0.9619672888794728, 1.0e-6);
    close(result.phase_fractions[oil], 0.03803261306877417, 1.0e-6);
    close(
        result.phase_mercury_mole_fractions[gas],
        1.2905203723491077e-9,
        1.0e-6,
    );
    close(
        result.phase_mercury_mole_fractions[oil],
        1.8584272845871318e-8,
        1.0e-6,
    );
}

#[test]
fn undersaturated_fluid_matches_the_capture() {
    let (names, z) = feed(GAS_NAMES, GAS_MOLES, &["water"], &[0.02], 5.0e-9);
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(303.15),
        pascals(6.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.free_mercury_state, "none");
    close(result.saturation_ratio, 0.042054507584566164, 1.0e-6);
    let gas = phase_of(&result, "gas");
    close(
        result.phase_mercury_mole_fractions[gas],
        5.088098847811451e-9,
        1.0e-6,
    );
}

#[test]
fn solid_mercury_matches_the_capture() {
    let (names, z) = feed(
        &[
            "nitrogen", "CO2", "methane", "ethane", "propane", "n-butane",
        ],
        &[0.01, 0.02, 0.87, 0.07, 0.02, 0.01],
        &[],
        &[],
        1.0e-7,
    );
    let result = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(223.15),
        pascals(3.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(result.free_mercury_state, "solid");
    close(result.free_mercury_fraction, 9.9924758605145e-8, 1.0e-6);
    let gas = phase_of(&result, "gas");
    close(
        result.phase_mercury_mole_fractions[gas],
        3.3500391559956975e-11,
        1.0e-6,
    );
}

#[test]
fn solubility_is_continuous_across_the_melting_point() {
    let (names, z) = feed(&["methane"], &[1.0], &[], &[], 1.0e-6);
    let below = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(234.311),
        pascals(1.01325e5),
        &z,
        None,
    )
    .expect("the state converges");
    let above = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(234.331),
        pascals(1.01325e5),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(below.free_mercury_state, "solid");
    assert_eq!(above.free_mercury_state, "liquid");
    let gas_below = phase_of(&below, "gas");
    let gas_above = phase_of(&above, "gas");
    let x_below = below.phase_mercury_mole_fractions[gas_below];
    let x_above = above.phase_mercury_mole_fractions[gas_above];
    close(x_below, x_above, 0.01);
    assert!(x_below < x_above);
}

#[test]
fn feed_close_to_saturation_is_classified_consistently() {
    let capacity = 5.101568897391114e-8;
    let (names, z) = light_gas(0.999 * capacity);
    let below = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(293.15),
        pascals(5.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(below.free_mercury_state, "none");
    close(below.saturation_ratio, 0.9990000018499392, 1.0e-6);

    let (names, z) = light_gas(1.001 * capacity);
    let above = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(293.15),
        pascals(5.0e6),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(above.free_mercury_state, "liquid");
    close(above.saturation_ratio, 1.0010018534324079, 1.0e-6);
    close(above.free_mercury_fraction, 5.101568636870937e-11, 1.0e-6);
}

#[test]
fn srk_is_accepted_and_reports_a_free_phase() {
    let names = ["methane", "propane", "mercury"];
    let z = [0.9 / 1.000001, 0.1 / 1.000001, 1.0e-6 / 1.000001];
    let result =
        mercury_phase_equilibrium(&names, "srk", kelvins(293.15), pascals(5.0e6), &z, None)
            .expect("the state converges");
    assert!(result.free_mercury_fraction > 0.0);
    assert_eq!(result.free_mercury_state, "liquid");
    assert!(result.pure_mercury_fugacity.value > 0.0);
}
