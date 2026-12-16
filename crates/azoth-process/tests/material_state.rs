//! Material-state transfers, fixed-root reads and extraction against the TegPhaseOps capture.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{FluidPackage, tp_multiflash};
use azoth_process::material_state::{MaterialState, PhaseKind, PhaseStatus};

const NAMES: [&str; 7] = [
    "methane", "ethane", "propane", "CO2", "nitrogen", "water", "TEG",
];
const Z: [f64; 7] = [0.80, 0.03, 0.02, 0.02, 0.01, 0.005, 0.115];
const WATER: usize = 5;
const TEG: usize = 6;

fn captured_state() -> (MaterialState, usize, usize) {
    let components: Vec<String> = NAMES.iter().map(|name| (*name).to_string()).collect();
    let (mixture, _) = FluidPackage::StatoilCpa
        .mixture_of(&NAMES, None)
        .expect("the package resolves");
    let flash = tp_multiflash(&mixture, kelvins(303.15), pascals(70.0e5), &Z)
        .expect("the capture state flashes");
    let gas = if flash.x[0][WATER] < flash.x[1][WATER] {
        0
    } else {
        1
    };
    let aqueous = 1 - gas;
    let mut kinds = vec![PhaseKind::Aqueous; 2];
    kinds[gas] = PhaseKind::Gas;
    let state = MaterialState::from_flash_result(
        FluidPackage::StatoilCpa,
        components,
        kelvins(303.15),
        pascals(70.0e5),
        1.0,
        &flash,
        &kinds,
    )
    .expect("the material state builds");
    (state, gas, aqueous)
}

#[test]
fn the_captured_two_phase_state_is_reproduced() {
    let (state, gas, aqueous) = captured_state();
    assert_eq!(state.phases.len(), 2);
    assert!((state.phase_moles(gas).expect("gas") - 0.875_003_448_790_279_6).abs() < 1.0e-9);
    assert!(
        (state.phase_moles(aqueous).expect("aqueous") - 0.124_996_551_209_720_67).abs() < 1.0e-9
    );
    assert!((state.phase_fraction(gas).expect("gas") - 0.875_003_448_790_279_4).abs() < 1.0e-12);
    assert!(
        (state.phase_composition(aqueous).expect("aqueous")[WATER] - 0.039_865_893_992_794_686)
            .abs()
            < 1.0e-12
    );
    assert!(
        (state.phase_composition(aqueous).expect("aqueous")[TEG] - 0.920_024_668_591_125_6).abs()
            < 1.0e-12
    );
    let total = state.total_enthalpy().expect("enthalpy");
    assert!(
        (total - (-9_727.131_300_670_955)).abs() < 1.0e-3,
        "total enthalpy {total}"
    );
}

#[test]
fn a_signed_transfer_changes_amounts_and_leaves_stored_composition() {
    let (mut state, gas, aqueous) = captured_state();
    let water = state.component_index("water").expect("water");
    let before_x = state.phase_composition(gas).expect("gas").to_vec();
    let before_beta = state.phase_fraction(gas).expect("gas");
    let before_total = state.component_total(water).expect("water total");
    let delta = 1.0e-5;
    state
        .transfer_component(gas, aqueous, water, delta)
        .expect("transfer");
    assert!((state.phase_composition(gas).expect("gas")[water] - before_x[water]).abs() < 1.0e-15);
    assert!((state.phase_fraction(gas).expect("gas") - before_beta).abs() < 1.0e-15);
    assert!((state.component_total(water).expect("water total") - before_total).abs() < 1.0e-15);
    state.recompute_compositions().expect("x");
    assert!(state.phase_composition(gas).expect("gas")[water] < before_x[water]);
    assert!(state.phase_composition(aqueous).expect("aqueous")[water] > 0.039_865_893_992_794_686);
    state.recompute_phase_fractions().expect("beta");
    assert!((state.phase_fraction(gas).expect("gas") - (before_beta - delta)).abs() < 1.0e-12);
}

#[test]
fn extraction_preserves_the_phase_state() {
    let (state, gas, _) = captured_state();
    let parent_enthalpy = state.phase_enthalpy(gas).expect("parent enthalpy");
    let extracted = state.extract_phase(gas).expect("extract");
    assert_eq!(extracted.phases.len(), 1);
    assert_eq!(extracted.phases[0].kind, PhaseKind::Gas);
    assert_eq!(extracted.phases[0].status, PhaseStatus::Equilibrium);
    assert!(
        (extracted.phase_moles(0).expect("moles") - state.phase_moles(gas).expect("moles")).abs()
            < 1.0e-15
    );
    assert!((extracted.phase_enthalpy(0).expect("enthalpy") - parent_enthalpy).abs() < 1.0e-9);
}

#[test]
fn property_reads_use_the_stored_root() {
    let (state, gas, _) = captured_state();
    let coefficients = state.phase_fugacity_coefficients(gas).expect("phi");
    assert_eq!(coefficients.len(), NAMES.len());
    assert!((coefficients[0] - 0.901_404_528_791_596_4).abs() < 1.0e-6);
    assert!((coefficients[6] - 0.140_545_364_774_361_33).abs() < 1.0e-6);
}
