//! `process.simple_teg_absorber` against the classic-SRK capture.

use azoth_core::units::{kelvins, pascals};
use azoth_process::simple_teg_absorber;

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = 1.0_f64.max(actual.abs()).max(expected.abs());
    assert!(
        (actual - expected).abs() <= tolerance * scale,
        "{what}: {actual} vs {expected} ({})",
        (actual - expected).abs() / scale
    );
}

#[test]
fn the_classic_srk_capture_matches() {
    let result = simple_teg_absorber(
        "classic_srk",
        &names(&["methane", "ethane", "propane", "CO2", "nitrogen", "water"]),
        489.4970603565764,
        &[0.899, 0.05, 0.02, 0.02, 0.01, 0.001],
        pascals(7.0e6),
        kelvins(303.15),
        &names(&["TEG", "water"]),
        0.18578688698316137,
        &[0.995, 0.005],
        pascals(7.0e6),
        kelvins(308.15),
        Some(6.0),
        Some(0.25),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the classic capture resolves");
    close(result.gas_out_n, 489.0569038083012, 5.0e-4, "gas_out_n");
    assert_eq!(result.gas_out_z.len(), 7);
    let expected_gas_z = [
        0.8998075504732166,
        0.05004492709295784,
        0.020017993803828297,
        0.020017322524528064,
        0.010008993078765672,
        0.00010321295099631364,
        7.570725803180358e-11,
    ];
    for (index, (actual, expected)) in result.gas_out_z.iter().zip(expected_gas_z).enumerate() {
        close(*actual, expected, 5.0e-4, &format!("gas_out_z[{index}]"));
    }
    close(result.gas_out_p.value, 7.0e6, 5.0e-4, "gas_out_p");
    close(
        result.gas_out_t.value,
        303.5451646692401,
        5.0e-4,
        "gas_out_t",
    );
    close(
        result.gas_out_h.value,
        -227.6693960971347,
        5.0e-4,
        "gas_out_h",
    );
    assert_eq!(result.gas_out_phase_count, 1.0);

    close(
        result.solvent_out_n,
        0.6259434352583947,
        5.0e-4,
        "solvent_out_n",
    );
    let expected_solvent_z = [
        0.0012183254204770006,
        5.738926658756022e-5,
        5.011599011957161e-6,
        0.0005294899426909117,
        5.4928699839827255e-6,
        0.7028574209151844,
        0.29532686998606417,
    ];
    for (index, (actual, expected)) in result
        .solvent_out_z
        .iter()
        .zip(expected_solvent_z)
        .enumerate()
    {
        close(
            *actual,
            expected,
            5.0e-4,
            &format!("solvent_out_z[{index}]"),
        );
    }
    close(result.solvent_out_p.value, 7.0e6, 5.0e-4, "solvent_out_p");
    close(
        result.solvent_out_t.value,
        303.5451646692401,
        5.0e-4,
        "solvent_out_t",
    );
    close(
        result.solvent_out_h.value,
        -68320.04295785479,
        5.0e-4,
        "solvent_out_h",
    );
    assert_eq!(result.solvent_out_phase_count, 1.0);

    close(result.kwater, 0.00041553303299846355, 5.0e-4, "kwater");
    close(
        result.absorption_factor,
        2.670609060005284,
        5.0e-4,
        "absorption_factor",
    );
    close(
        result.absorption_efficiency,
        0.8432142483058848,
        5.0e-4,
        "absorption_efficiency",
    );
    close(
        result.number_of_theoretical_stages,
        1.5,
        5.0e-4,
        "number_of_theoretical_stages",
    );
    close(result.ntu, 1.3076205319505896, 5.0e-4, "ntu");
    close(
        result
            .equilibrium_liquid_teg_weight_fraction
            .expect("TEG is present"),
        0.8113174234673721,
        5.0e-4,
        "equilibrium_liquid_teg_weight_fraction",
    );
    assert!(result.equilibrium_liquid_glycol_rich);
    assert!(!result.has_hydrocarbon_liquid);
    assert_eq!(result.hydrocarbon_liquid_mole_fraction, 0.0);
    assert!(result.hydrocarbon_liquid_n.is_none());
    assert!(result.hydrocarbon_liquid_z.is_none());
}

#[test]
fn the_hydrocarbon_rich_solvent_capture_matches() {
    let components = names(&[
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
        "water",
        "TEG",
    ]);
    let gas_z = [
        0.00803132355209889,
        0.015058731660185417,
        0.8232106640901361,
        0.08031323552098889,
        0.040156617760494444,
        0.006023492664074166,
        0.010039154440123611,
        0.003011746332037083,
        0.003011746332037083,
        0.006023492664074168,
        0.003011746332037084,
        0.001505873166018542,
        0.0006021754856944797,
        0.0,
    ];
    let solvent_z = [
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.006629757177472505,
        0.9933702428225136,
    ];
    let result = simple_teg_absorber(
        "statoil_cpa",
        &components,
        7616.069700191417,
        &gas_z,
        pascals(5_982_000.0),
        kelvins(296.65),
        &components,
        25.193324051264426,
        &solvent_z,
        pascals(5_982_000.0),
        kelvins(302.9),
        Some(4.0),
        Some(0.7),
        None,
        Some("rich_solvent_outlet"),
        None,
        Some(3.1),
        Some(kelvins(230.0)),
        Some(kelvins(5.0)),
    )
    .expect("the rich-solvent capture resolves");
    close(result.gas_out_n, 7458.779100345184, 5.0e-4, "gas_out_n");
    close(
        result.solvent_out_n,
        182.4839238974977,
        5.0e-4,
        "solvent_out_n",
    );
    assert_eq!(result.solvent_out_phase_count, 2.0);
    assert!(result.equilibrium_liquid_glycol_rich);
    assert!(result.has_hydrocarbon_liquid);
    close(
        result
            .hydrocarbon_liquid_n
            .expect("hydrocarbon liquid present"),
        150.97756707538633,
        5.0e-4,
        "hydrocarbon_liquid_n",
    );
    close(
        result.hydrocarbon_liquid_p.expect("pressure").value,
        5_982_000.0,
        5.0e-4,
        "hydrocarbon_liquid_p",
    );
    close(
        result.hydrocarbon_liquid_t.expect("temperature").value,
        297.1351364085098,
        5.0e-4,
        "hydrocarbon_liquid_t",
    );
    close(
        result.hydrocarbon_liquid_h.expect("enthalpy").value,
        -17_969.918804835994,
        5.0e-4,
        "hydrocarbon_liquid_h",
    );
    let expected_z = [
        0.0008715776660392613,
        0.010159715697643642,
        0.23856340857600414,
        0.09283162712198885,
        0.12591960644760072,
        0.035129506354851056,
        0.07589746320324033,
        0.038696755794653565,
        0.04658347172713862,
        0.1588315957030338,
        0.11043267635522651,
        0.06587575939772915,
        3.459697832589133e-05,
        0.00017223897652454215,
    ];
    let z = result.hydrocarbon_liquid_z.expect("composition");
    assert_eq!(z.len(), expected_z.len());
    for (index, (actual, expected)) in z.iter().zip(expected_z).enumerate() {
        close(
            *actual,
            expected,
            5.0e-4,
            &format!("hydrocarbon_liquid_z[{index}]"),
        );
    }
    close(
        result
            .lean_teg_equilibrium_water_dew_point
            .expect("lean-TEG dew point")
            .value,
        220.17510035020445,
        1.0e-6,
        "lean_teg_equilibrium_water_dew_point",
    );
    close(
        result.gas_load_factor,
        0.080756508678626770,
        1.0e-6,
        "gas_load_factor",
    );
    close(
        result.fs_factor,
        2.6045388683371130,
        1.0e-6,
        "fs_factor",
    );
    close(result.max_allowable_fs_factor, 3.0, 1.0e-12, "max_fs");
    close(
        result.fs_factor_utilization,
        0.86817962277903770,
        1.0e-6,
        "fs_factor_utilization",
    );
    assert!(result.fs_factor_within_design_limit);
    close(
        result.minimum_diameter_for_fs_limit,
        2.8884608660853540,
        1.0e-6,
        "minimum_diameter_for_fs_limit",
    );
    assert_eq!(result.adequate_teg_quality_margin, Some(true));
}
