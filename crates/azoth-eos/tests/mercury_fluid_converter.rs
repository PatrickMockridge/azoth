//! The mercury fluid converter against the NeqSim capture.
//!
//! Values are `validation/neqsim/captures/mercury_fluid_converter_probe.tsv`, recorded
//! from NeqSim at 588eeac. The source slate is the probe's `fluid1.e300`; a base row's
//! constants are ignored by the converter, so only its name, moles and molar mass are
//! repeated here, while a pseudo row states everything it preserves.

#![allow(clippy::excessive_precision)] // the literals are the capture's digits, kept verbatim

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{
    MercuryFluidComponent, mercury_fluid_converter, mercury_phase_equilibrium, umr_pru_mc_flash,
};

fn base(name: &str, moles: f64, molar_mass: f64) -> MercuryFluidComponent {
    MercuryFluidComponent {
        name: name.to_string(),
        pseudo_component: false,
        moles,
        molar_mass,
        normal_liquid_density: 0.0,
        critical_temperature: 0.0,
        critical_pressure: 0.0,
        acentric_factor: 0.0,
        normal_boiling_point: 0.0,
        critical_volume: 0.0,
        parachor: 0.0,
        rackett_z: 0.0,
        volume_correction: 0.0,
    }
}

#[allow(clippy::too_many_arguments)] // the row is the capture's, field for field
fn pseudo(
    name: &str,
    moles: f64,
    molar_mass: f64,
    density: f64,
    tc: f64,
    pc_bar: f64,
    omega: f64,
    tb: f64,
    vc_cm3: f64,
    parachor: f64,
    rackett_z: f64,
    volume_correction: f64,
) -> MercuryFluidComponent {
    MercuryFluidComponent {
        name: name.to_string(),
        pseudo_component: true,
        moles,
        molar_mass,
        normal_liquid_density: density,
        critical_temperature: tc,
        critical_pressure: pc_bar * 1.0e5,
        acentric_factor: omega,
        normal_boiling_point: tb,
        critical_volume: vc_cm3 * 1.0e-6,
        parachor,
        rackett_z,
        volume_correction,
    }
}

/// The probe's 22-row `fluid1.e300` slate.
fn e300() -> Vec<MercuryFluidComponent> {
    vec![
        base("nitrogen", 0.00357, 0.0280135),
        base("CO2", 0.01028, 0.0440098),
        base("methane", 0.571653, 0.0160429),
        base("ethane", 0.045892, 0.0300698),
        base("propane", 0.027131, 0.0440968),
        base("i-butane", 0.00542, 0.0581237),
        base("n-butane", 0.013881, 0.0581237),
        base("i-pentane", 0.00573, 0.0721506),
        base("n-pentane", 0.00805, 0.0721506),
        base("n-hexane", 0.01176, 0.0851),
        pseudo(
            "C7",
            0.022521,
            0.0913,
            714.53798,
            527.669,
            30.725,
            0.32171,
            365.1,
            454.36,
            272.942,
            0.2623299475,
            0.056615,
        ),
        pseudo(
            "C8",
            0.025721,
            0.1047,
            721.29962,
            553.949,
            27.8786,
            0.36663,
            389.9,
            480.19,
            304.298,
            0.2583882175,
            0.079972,
        ),
        pseudo(
            "C9", 0.018431, 0.1198, 728.91908, 579.636, 25.1398, 0.41648, 415.4, 533.02, 339.632,
            0.25401388, 0.090897,
        ),
        pseudo(
            "C10-C12",
            0.045402,
            0.1477631,
            743.02926026,
            622.942,
            21.6669,
            0.50584,
            462.297,
            636.83,
            407.069,
            0.24617254,
            0.104318,
        ),
        pseudo(
            "C13-C14",
            0.029981,
            0.1807557,
            759.67732622,
            666.834,
            19.1244,
            0.60076,
            508.144,
            757.11,
            482.957,
            0.23784331,
            0.108036,
        ),
        pseudo(
            "C15-C16",
            0.025641,
            0.2132724,
            776.08525304,
            706.246,
            17.4631,
            0.69007,
            547.043,
            889.63,
            559.054,
            0.2300063575,
            0.10124,
        ),
        pseudo(
            "C17-C19",
            0.033021,
            0.2498889,
            794.56193894,
            747.081,
            16.1506,
            0.78285,
            585.667,
            1050.05,
            645.09,
            0.2218649125,
            0.085802,
        ),
        pseudo(
            "C20-C22",
            0.026731,
            0.2882513,
            813.91960598,
            786.847,
            15.1782,
            0.87002,
            623.616,
            1223.86,
            734.682,
            0.214215745,
            0.065887,
        ),
        pseudo(
            "C23-C25",
            0.021591,
            0.3236568,
            831.78522128,
            821.763,
            14.5255,
            0.94131,
            658.686,
            1388.86,
            817.404,
            0.2079600475,
            0.046875,
        ),
        pseudo(
            "C26-C28",
            0.016941,
            0.3595848,
            849.91449008,
            855.619,
            14.0013,
            1.00419,
            691.204,
            1560.97,
            901.299,
            0.2024423275,
            0.026036,
        ),
        pseudo(
            "C29-C33",
            0.018971,
            0.4014829,
            871.05627134,
            894.027,
            13.5329,
            1.06491,
            725.969,
            1768.32,
            1000.122,
            0.1971141475,
            0.002593,
        ),
        pseudo(
            "C34-C80",
            0.01168,
            0.5656066,
            953.87309036,
            1061.556,
            12.5974,
            1.04501,
            817.977,
            2865.16,
            1473.547,
            0.1988603725,
            -0.045217,
        ),
    ]
}

/// The probe's methane/ethane gas, a base slate whose constants are the databank's.
fn gas() -> Vec<MercuryFluidComponent> {
    vec![base("methane", 0.9, 0.016043), base("ethane", 0.1, 0.03007)]
}

fn close(actual: f64, expected: f64, relative: f64) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs().max(f64::MIN_POSITIVE),
        "{actual} is not within {relative} of {expected}"
    );
}

#[test]
fn the_e300_slate_converts_to_the_capture() {
    let result =
        mercury_fluid_converter(&e300(), Some(100.0), Some("ug/Sm3")).expect("the slate converts");
    assert_eq!(result.source_component_count, 22);
    assert_eq!(result.converted_component_count, 23);
    close(result.converted_moles, 0.99999901178703810, 1.0e-12);
    close(result.mercury_moles, 1.1787038175365022e-08, 1.0e-12);
    close(
        result.mercury_mole_fraction,
        1.1787049823480439e-08,
        1.0e-12,
    );
    assert!(result.mercury_replaced);
    assert!(!result.mercury_removed);

    let pseudo_count = result
        .converted
        .iter()
        .filter(|row| row.pseudo_component)
        .count();
    assert_eq!(pseudo_count, 12);
    let c7 = result
        .converted
        .iter()
        .find(|row| row.name == "C7_PC")
        .expect("the first cut is renamed");
    close(c7.moles, 0.022521, 1.0e-12);
    close(c7.critical_temperature, 527.669, 1.0e-12);
    close(c7.critical_pressure, 30.725e5, 1.0e-12);
    close(c7.acentric_factor, 0.32171, 1.0e-12);
    close(c7.normal_boiling_point, 365.1, 1.0e-12);
    close(c7.critical_volume, 454.36e-6, 1.0e-12);
    close(c7.parachor, 272.942, 1.0e-12);
    close(c7.rackett_z, 0.2623299475, 1.0e-12);
    close(c7.volume_correction, 0.056615, 1.0e-12);
    close(c7.normal_liquid_density, 714.53798, 1.0e-12);

    let nitrogen = result
        .converted
        .iter()
        .find(|row| row.name == "nitrogen")
        .expect("a base row keeps its name");
    close(nitrogen.critical_temperature, 126.1, 1.0e-12);
    close(nitrogen.critical_pressure, 33.944e5, 1.0e-12);
    close(nitrogen.acentric_factor, 0.0403, 1.0e-12);
    close(nitrogen.normal_boiling_point, 77.4, 1.0e-12);
    close(nitrogen.rackett_z, 0.287023675, 1.0e-12);
    assert_eq!(nitrogen.volume_correction, 0.0);
}

fn gas_fraction(result: &azoth_eos::UmrPruMcFlashResult) -> f64 {
    let gas = result
        .z_factor
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(index, _)| index)
        .expect("a phase");
    result.phase_fractions[gas]
}

#[test]
fn the_converted_slate_flashes_to_the_capture() {
    let converted = mercury_fluid_converter(&e300(), Some(100.0), Some("ug/Sm3"))
        .expect("the slate converts")
        .converted;
    let flash_rows: Vec<MercuryFluidComponent> =
        converted.iter().map(MercuryFluidComponent::from).collect();
    let total: f64 = converted.iter().map(|row| row.moles).sum();
    let z: Vec<f64> = converted.iter().map(|row| row.moles / total).collect();
    let at_60_bar = umr_pru_mc_flash(&[], &flash_rows, kelvins(333.15), pascals(60.0e5), &z)
        .expect("the state flashes");
    close(gas_fraction(&at_60_bar), 0.5585891792801049, 1.0e-9);
    let at_1_bar = umr_pru_mc_flash(&[], &flash_rows, kelvins(288.15), pascals(1.01325e5), &z)
        .expect("the state flashes");
    close(gas_fraction(&at_1_bar), 0.6864445067305973, 1.0e-9);
}

#[test]
fn the_content_units_round_trip() {
    let cases = [
        ("50.0", "ug/Sm3", 5.8935249117402196e-09),
        ("50.0", "ug/Nm3", 5.5867326161203840e-09),
        ("20.0", "ug/kg", 1.7393519759291914e-09),
        ("3.0", "ppb", 3.0000000000000000e-09),
        ("2.0e-8", "mole fraction", 2.0000000000000000e-08),
    ];
    for (content, unit, expected) in cases {
        let content: f64 = content.parse().expect("a number");
        let result = mercury_fluid_converter(&gas(), Some(content), Some(unit))
            .expect("the content converts");
        assert_eq!(result.converted_component_count, 3);
        close(result.mercury_mole_fraction, expected, 1.0e-9);
    }
}

#[test]
fn a_converted_content_reads_back_in_the_phase_equilibrium() {
    let result =
        mercury_fluid_converter(&gas(), Some(50.0), Some("ug/Sm3")).expect("the content converts");
    let names: Vec<&str> = result
        .converted
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    let total: f64 = result.converted.iter().map(|row| row.moles).sum();
    let z: Vec<f64> = result
        .converted
        .iter()
        .map(|row| row.moles / total)
        .collect();
    let equilibrium = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(293.15),
        pascals(50.0e5),
        &z,
        None,
    )
    .expect("the state converges");
    assert_eq!(equilibrium.phase_count, 1);
    close(equilibrium.phase_mercury_ug_sm3[0], 50.0, 1.0e-9);
}

#[test]
fn keep_replace_and_remove() {
    let mut wet = gas();
    wet.push(base("mercury", 1.0e-7, 0.2006));

    let kept = mercury_fluid_converter(&wet, None, None).expect("the mercury is kept");
    assert_eq!(kept.converted_component_count, 3);
    close(kept.mercury_moles, 1.0e-7, 1.0e-12);
    assert!(!kept.mercury_replaced);
    assert!(!kept.mercury_removed);

    let replaced =
        mercury_fluid_converter(&wet, Some(5.0e-9), Some("mole fraction")).expect("it replaces");
    assert_eq!(replaced.converted_component_count, 3);
    close(replaced.mercury_mole_fraction, 5.0e-9, 1.0e-12);
    assert!(replaced.mercury_replaced);

    let removed = mercury_fluid_converter(&wet, Some(0.0), Some("ug/Sm3")).expect("it removes");
    assert_eq!(removed.converted_component_count, 2);
    assert_eq!(removed.mercury_moles, 0.0);
    assert!(removed.mercury_removed);
}

#[test]
fn invalid_contents_are_refused() {
    assert!(mercury_fluid_converter(&gas(), Some(-1.0), Some("ppb")).is_err());
    assert!(mercury_fluid_converter(&gas(), Some(1.0), Some("mg/l")).is_err());
    assert!(mercury_fluid_converter(&gas(), Some(1.5), Some("mole fraction")).is_err());
    assert!(mercury_fluid_converter(&gas(), Some(2.0e9), Some("ug/kg")).is_err());
    assert!(mercury_fluid_converter(&[], Some(1.0), Some("ppb")).is_err());
}
