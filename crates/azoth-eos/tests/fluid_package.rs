//! The two fluid packages against the captured classic-SRK and Statoil-CPA states.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::hydrate_inhibitor_wt::{PhaseLabel, label};
use azoth_eos::{FluidPackage, Mixture, molar_enthalpy_entropy, tp_multiflash};

const NAMES: [&str; 7] = [
    "methane", "ethane", "propane", "CO2", "nitrogen", "water", "TEG",
];
const Z: [f64; 7] = [0.80, 0.03, 0.02, 0.02, 0.01, 0.005, 0.115];
const WATER: usize = 5;
const TEG: usize = 6;

struct Captured {
    enthalpy: f64,
    gas_fraction: f64,
    aqueous_fraction: f64,
    gas_x: Vec<f64>,
    aqueous_x: Vec<f64>,
    gas_ln_phi: Vec<f64>,
    aqueous_ln_phi: Vec<f64>,
    gas_entropy: f64,
    aqueous_entropy: f64,
    gas_density: f64,
    aqueous_density: f64,
    gas_label: PhaseLabel,
    aqueous_label: PhaseLabel,
}

fn density(mixture: &Mixture, x: &[f64], z_factor: f64) -> f64 {
    let molar_mass: f64 = x
        .iter()
        .zip(mixture.components())
        .map(|(fraction, component)| fraction * component.molar_mass.unwrap_or(0.0))
        .sum();
    molar_mass / (z_factor * 8.314_462_618 * 303.15 / 70.0e5)
}

fn near(got: f64, want: f64, what: &str) {
    let scale = want.abs().max(1.0e-14);
    assert!(
        (got - want).abs() <= 1.0e-6 * scale,
        "{what}: got {got:.17e}, want {want:.17e}"
    );
}

fn flash(package: FluidPackage) -> Captured {
    let (mixture, ideal_gas) = package
        .mixture_of(&NAMES, None)
        .expect("the package resolves");
    let reduced = mixture
        .reduced_parameters(kelvins(303.15), pascals(70.0e5))
        .expect("the reduced parameters");
    let result = tp_multiflash(&mixture, kelvins(303.15), pascals(70.0e5), &Z)
        .expect("the capture state flashes");
    assert_eq!(result.phase_count, 2, "the capture state has two phases");
    let gas = if result.x[0][WATER] < result.x[1][WATER] {
        0
    } else {
        1
    };
    let aqueous = 1 - gas;
    let mut enthalpy = 0.0;
    let mut entropy = [0.0; 2];
    for (index, entry) in entropy.iter_mut().enumerate() {
        let state = molar_enthalpy_entropy(
            &mixture,
            &ideal_gas,
            kelvins(303.15),
            pascals(70.0e5),
            &result.x[index],
            result.z_factor[index],
        )
        .expect("the captured phase evaluates");
        enthalpy += result.phase_fractions[index] * state.h.value;
        *entry = result.phase_fractions[index] * state.s.value;
    }
    let total: f64 = (0..2)
        .map(|index| result.phase_fractions[index] * result.x[index][0])
        .sum();
    assert!((total - Z[0]).abs() < 1.0e-12, "material balance");
    Captured {
        enthalpy,
        gas_fraction: result.phase_fractions[gas],
        aqueous_fraction: result.phase_fractions[aqueous],
        gas_x: result.x[gas].clone(),
        aqueous_x: result.x[aqueous].clone(),
        gas_ln_phi: result.ln_phi[gas].clone(),
        aqueous_ln_phi: result.ln_phi[aqueous].clone(),
        gas_entropy: entropy[gas],
        aqueous_entropy: entropy[aqueous],
        gas_density: density(&mixture, &result.x[gas], result.z_factor[gas]),
        aqueous_density: density(&mixture, &result.x[aqueous], result.z_factor[aqueous]),
        gas_label: label(&mixture, &reduced, &result.x[gas], result.z_factor[gas])
            .expect("the gas label"),
        aqueous_label: label(
            &mixture,
            &reduced,
            &result.x[aqueous],
            result.z_factor[aqueous],
        )
        .expect("the aqueous label"),
    }
}

#[test]
fn the_classic_srk_package_reproduces_the_capture() {
    let state = flash(FluidPackage::ClassicSrk);
    assert!((state.gas_fraction - 0.878_081_397_410_687_4).abs() < 1.0e-9);
    assert!((state.aqueous_fraction - 0.121_918_602_589_312_64).abs() < 1.0e-9);
    assert!((state.aqueous_x[WATER] - 0.040_933_531_060_924_12).abs() < 1.0e-9);
    assert!((state.aqueous_x[TEG] - 0.943_252_279_075_996_6).abs() < 1.0e-9);
    assert!((state.gas_x[WATER] - 1.075_195_770_406_142_1e-5).abs() < 1.0e-12);
    assert!((state.gas_x[TEG] - 2.810_524_983_651_183e-10).abs() < 1.0e-15);
    assert!(
        (state.enthalpy - (-14_021.953_431_652_011)).abs() < 1.0e-2,
        "enthalpy {}",
        state.enthalpy
    );
    let expected_gas_x = [
        0.9093878733280977,
        0.03403398529266623,
        0.022696046946249222,
        0.022490494497079502,
        0.011380847697150821,
        1.0751957704061421e-5,
        2.810524983651183e-10,
    ];
    let expected_aqueous_x = [
        0.012167342533081214,
        0.000946456342822403,
        0.0005825475375293883,
        0.002062976101968941,
        5.4867347677291195e-5,
        0.04093353106092412,
        0.9432522790759966,
    ];
    let expected_gas_phi = [
        0.9014754698860383,
        0.6720731806623852,
        0.5316317172274825,
        0.782040687986347,
        1.064371013870354,
        0.7591287501001217,
        0.06631176085227247,
    ];
    let expected_aqueous_phi = [
        67.3763279200619,
        24.167336317128154,
        20.712367034616275,
        8.525780678226413,
        220.776926806773,
        0.00019939936774423717,
        1.9758326030177673e-11,
    ];
    let expected_gas_s = -27.383110265142484;
    let expected_aqueous_s = -25.630669230508573;
    for i in 0..7 {
        near(
            state.gas_x[i],
            expected_gas_x[i],
            &format!("classic gas x[{i}]"),
        );
        near(
            state.aqueous_x[i],
            expected_aqueous_x[i],
            &format!("classic aqueous x[{i}]"),
        );
        near(
            state.gas_ln_phi[i].exp(),
            expected_gas_phi[i],
            &format!("classic gas phi[{i}]"),
        );
        near(
            state.aqueous_ln_phi[i].exp(),
            expected_aqueous_phi[i],
            &format!("classic aqueous phi[{i}]"),
        );
    }
    near(state.gas_entropy, expected_gas_s, "classic gas entropy");
    near(
        state.aqueous_entropy,
        expected_aqueous_s,
        "classic aqueous entropy",
    );
    near(state.gas_density, 56.45664334928545, "classic gas density");
    near(
        state.aqueous_density,
        851.7472999600237,
        "classic aqueous density",
    );
    assert_eq!(state.gas_label, PhaseLabel::Gas);
    assert_eq!(state.aqueous_label, PhaseLabel::Aqueous);
}

#[test]
fn the_statoil_cpa_package_reproduces_the_capture() {
    let state = flash(FluidPackage::StatoilCpa);
    assert!((state.gas_fraction - 0.875_003_448_790_279_4).abs() < 1.0e-9);
    assert!((state.aqueous_fraction - 0.124_996_551_209_720_64).abs() < 1.0e-9);
    assert!((state.aqueous_x[WATER] - 0.039_865_893_992_794_686).abs() < 1.0e-9);
    assert!((state.aqueous_x[TEG] - 0.920_024_668_591_125_6).abs() < 1.0e-9);
    assert!((state.gas_x[WATER] - 1.931_505_532_710_697e-5).abs() < 1.0e-12);
    assert!((state.gas_x[TEG] - 1.021_694_520_367_026_7e-7).abs() < 1.0e-12);
    assert!(
        (state.enthalpy - (-9_727.131_300_670_955)).abs() < 1.0e-2,
        "enthalpy {}",
        state.enthalpy
    );
    let expected_gas_x = [
        0.9108337921456291,
        0.033807844903887156,
        0.022335819526296527,
        0.021601193402154058,
        0.011401932797254086,
        1.931505532710697e-5,
        1.0216945203670267e-7,
    ];
    let expected_aqueous_x = [
        0.02413899078237505,
        0.003344245172156238,
        0.0036487477335301966,
        0.008791292755592626,
        0.0001861609724255977,
        0.039865893992794686,
        0.9200246685911256,
    ];
    let expected_gas_phi = [
        0.9014045287915964,
        0.6723850217051931,
        0.5395193553576196,
        0.7825214383740065,
        1.0608491538117062,
        0.8238772787355122,
        0.14054536477436133,
    ];
    let expected_aqueous_phi = [
        34.01259450411913,
        6.797315196521649,
        3.302669253211996,
        1.9227430369622571,
        64.97457873274075,
        0.0003991691550792495,
        1.5607671615304126e-8,
    ];
    let expected_gas_s = -27.306543446086813;
    let expected_aqueous_s = -17.924857472668407;
    for i in 0..7 {
        near(
            state.gas_x[i],
            expected_gas_x[i],
            &format!("CPA gas x[{i}]"),
        );
        near(
            state.aqueous_x[i],
            expected_aqueous_x[i],
            &format!("CPA aqueous x[{i}]"),
        );
        near(
            state.gas_ln_phi[i].exp(),
            expected_gas_phi[i],
            &format!("CPA gas phi[{i}]"),
        );
        near(
            state.aqueous_ln_phi[i].exp(),
            expected_aqueous_phi[i],
            &format!("CPA aqueous phi[{i}]"),
        );
    }
    near(state.gas_entropy, expected_gas_s, "CPA gas entropy");
    near(
        state.aqueous_entropy,
        expected_aqueous_s,
        "CPA aqueous entropy",
    );
    near(state.gas_density, 56.301985656175034, "CPA gas density");
    near(
        state.aqueous_density,
        1053.581849208166,
        "CPA aqueous density",
    );
    assert_eq!(state.gas_label, PhaseLabel::Gas);
    assert_eq!(state.aqueous_label, PhaseLabel::Aqueous);
}

#[test]
fn packages_parse_by_name_and_refuse_others() {
    assert_eq!(
        FluidPackage::parse("classic_srk").expect("classic"),
        FluidPackage::ClassicSrk
    );
    assert_eq!(
        FluidPackage::parse("statoil_cpa").expect("cpa"),
        FluidPackage::StatoilCpa
    );
    assert!(FluidPackage::parse("pr").is_err());
}
