//! `process.simple_amine_regenerator`, against the PR rows of
//! `validation/neqsim/captures/amine_treating_probe.tsv`.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_process::{SimpleAmineRegeneratorResult, simple_amine_regenerator};

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[derive(Clone)]
struct Inputs {
    rich_amine_components: Vec<String>,
    rich_amine_n: f64,
    rich_amine_z: Vec<f64>,
    rich_amine_p: Pressure,
    rich_amine_t: ThermodynamicTemperature,
    amine_type: Option<&'static str>,
    amine_concentration_wt_pct: Option<f64>,
    lean_loading_target: Option<f64>,
    regeneration_efficiency: Option<f64>,
    reboiler_temperature: Option<ThermodynamicTemperature>,
    condenser_temperature: Option<ThermodynamicTemperature>,
    stripping_steam_mol_ratio: Option<f64>,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            rich_amine_components: names(&["co2", "water", "mdea"]),
            rich_amine_n: 100.0,
            rich_amine_z: vec![0.04, 0.78, 0.18],
            rich_amine_p: pascals(2.0e5),
            rich_amine_t: kelvins(333.15),
            amine_type: Some("MDEA"),
            amine_concentration_wt_pct: Some(50.0),
            lean_loading_target: Some(0.02),
            regeneration_efficiency: Some(0.95),
            reboiler_temperature: Some(kelvins(393.15)),
            condenser_temperature: Some(kelvins(323.15)),
            stripping_steam_mol_ratio: Some(1.5),
        }
    }
}

impl Inputs {
    fn run(self) -> azoth_core::Result<SimpleAmineRegeneratorResult> {
        simple_amine_regenerator(
            &self.rich_amine_components,
            self.rich_amine_n,
            &self.rich_amine_z,
            self.rich_amine_p,
            self.rich_amine_t,
            self.amine_type,
            self.amine_concentration_wt_pct,
            self.lean_loading_target,
            self.regeneration_efficiency,
            self.reboiler_temperature,
            self.condenser_temperature,
            self.stripping_steam_mol_ratio,
        )
    }
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = 1.0_f64.max(actual.abs()).max(expected.abs());
    assert!(
        (actual - expected).abs() <= tolerance * scale,
        "{what}: {actual} vs {expected} ({})",
        (actual - expected).abs() / scale
    );
}

/// `regenerator_standalone_pr`: the full stream run and every duty term.
#[test]
fn standalone_pr_matches_the_capture() {
    let result = Inputs::default()
        .run()
        .expect("the standalone state resolves");
    close(
        result.rich_loading,
        0.2222222222222222,
        1.0e-12,
        "rich loading",
    );
    close(
        result.lean_loading,
        0.030111111111111127,
        1.0e-12,
        "lean loading",
    );
    close(result.lean_amine_n, 96.542, 1.0e-12, "lean n");
    let z = &result.lean_amine_z;
    close(z[0], 0.005614136852354418, 1.0e-12, "lean CO2");
    close(z[1], 0.8079385138074621, 1.0e-12, "lean water");
    close(z[2], 0.18644734934018353, 1.0e-12, "lean mdea");
    close(result.lean_amine_p.value, 2.0e5, 1.0e-12, "lean p");
    close(result.lean_amine_t.value, 393.15, 1.0e-12, "lean t");
    close(
        result.lean_amine_h.value,
        -16559.002419661676,
        2.0e-4,
        "lean h",
    );
    close(result.acid_gas_n.expect("acid"), 3.8038, 1.0e-12, "acid n");
    let acid_z = result.acid_gas_z.expect("acid z");
    close(acid_z[0], 0.9090909090909091, 1.0e-12, "acid CO2");
    close(acid_z[1], 0.09090909090909091, 1.0e-12, "acid water");
    close(acid_z[2], 0.0, 1.0e-12, "acid mdea");
    close(
        result.acid_gas_p.expect("acid p").value,
        2.0e5,
        1.0e-12,
        "acid p",
    );
    close(
        result.acid_gas_t.expect("acid t").value,
        323.15,
        1.0e-12,
        "acid t",
    );
    close(
        result.acid_gas_h.expect("acid h").value,
        108.7433405381569,
        2.0e-4,
        "acid h",
    );
    close(
        result.desorption_duty.value,
        161680.71111111113,
        1.0e-12,
        "desorption",
    );
    close(
        result.sensible_duty.value,
        849561.6527999999,
        1.0e-12,
        "sensible",
    );
    close(result.stripping_duty.value, 211110.9, 1.0e-12, "stripping");
    close(
        result.reboiler_duty.value,
        1222353.263911111,
        1.0e-12,
        "reboiler",
    );
    close(
        result.specific_reboiler_duty.value,
        8031938.584276689,
        1.0e-12,
        "specific duty",
    );
}

/// `regenerator_co2_h2s_pr`: H2S strips without a lean target and enters no loading or duty.
#[test]
fn co2_h2s_strips_h2s_without_entering_loadings_or_duty() {
    let result = Inputs {
        rich_amine_components: names(&["co2", "h2s", "water", "mdea"]),
        rich_amine_z: vec![0.03, 0.005, 0.78, 0.185],
        rich_amine_t: kelvins(340.0),
        lean_loading_target: None,
        regeneration_efficiency: None,
        reboiler_temperature: None,
        condenser_temperature: None,
        stripping_steam_mol_ratio: None,
        ..Inputs::default()
    }
    .run()
    .expect("the CO2/H2S state resolves");
    close(
        result.rich_loading,
        0.16216216216216217,
        1.0e-12,
        "rich loading",
    );
    close(
        result.lean_loading,
        0.01760810810810812,
        1.0e-12,
        "lean loading",
    );
    close(result.lean_amine_n, 96.85075, 1.0e-12, "lean n");
    let acid_z = result.acid_gas_z.expect("acid z");
    close(acid_z[0], 0.7827054080355902, 1.0e-12, "acid CO2");
    close(acid_z[1], 0.13902405116085084, 1.0e-12, "acid H2S");
    close(acid_z[2], 0.07827054080355901, 1.0e-12, "acid water");
    close(acid_z[3], 0.0, 1.0e-12, "acid mdea");
    close(
        result.desorption_duty.value,
        128248.35675675675,
        1.0e-12,
        "desorption",
    );
    close(
        result.sensible_duty.value,
        759156.5956239996,
        1.0e-12,
        "sensible",
    );
    close(
        result.stripping_duty.value,
        163262.9625,
        1.0e-12,
        "stripping",
    );
    close(
        result.reboiler_duty.value,
        1050667.9148807563,
        1.0e-12,
        "reboiler",
    );
}

/// No acid gas: zero loadings and duties, and the zero-mole overhead is absent.
#[test]
fn no_acid_publishes_no_overhead_and_zero_duty() {
    let result = Inputs {
        rich_amine_components: names(&["mdea", "water"]),
        rich_amine_n: 50.0,
        rich_amine_z: vec![0.50, 0.50],
        rich_amine_p: pascals(1.0e6),
        lean_loading_target: None,
        regeneration_efficiency: None,
        reboiler_temperature: None,
        condenser_temperature: None,
        stripping_steam_mol_ratio: None,
        ..Inputs::default()
    }
    .run()
    .expect("the acid-free state resolves");
    assert_eq!(result.rich_loading, 0.0);
    assert_eq!(result.lean_loading, 0.0);
    assert!(result.acid_gas_n.is_none());
    assert!(result.acid_gas_z.is_none());
    assert!(result.acid_gas_p.is_none());
    assert!(result.acid_gas_t.is_none());
    assert!(result.acid_gas_h.is_none());
    assert_eq!(result.desorption_duty.value, 0.0);
    assert_eq!(result.sensible_duty.value, 0.0);
    assert_eq!(result.stripping_duty.value, 0.0);
    assert_eq!(result.reboiler_duty.value, 0.0);
    assert_eq!(result.specific_reboiler_duty.value, 0.0);
    close(result.lean_amine_n, 50.0, 1.0e-12, "lean n");
    close(result.lean_amine_t.value, 393.15, 1.0e-12, "lean t");
    close(
        result.lean_amine_h.value,
        -55581.952742968446,
        2.0e-4,
        "lean h",
    );
}

/// With no amine, CO2 never strips (the class gates CO2 on amine moles) while H2S still
/// strips on its own and the duty stays zero.
#[test]
fn no_amine_strips_only_h2s_and_no_duty() {
    let result = Inputs {
        rich_amine_components: names(&["co2", "h2s", "water"]),
        rich_amine_z: vec![0.04, 0.01, 0.95],
        ..Inputs::default()
    }
    .run()
    .expect("the amine-free state resolves");
    assert_eq!(result.rich_loading, 0.0);
    assert_eq!(result.lean_loading, 0.0);
    close(result.acid_gas_n.expect("acid"), 0.95, 1.0e-12, "acid n");
    let acid_z = result.acid_gas_z.expect("acid z");
    close(acid_z[0], 0.0, 1.0e-12, "acid CO2");
    close(acid_z[1], 1.0, 1.0e-12, "acid H2S");
    close(acid_z[2], 0.0, 1.0e-12, "acid water");
    assert_eq!(result.reboiler_duty.value, 0.0);
    close(result.lean_amine_n, 99.05, 1.0e-12, "lean n");
}

/// Zero efficiency strips nothing; the overhead is absent and the lean outlet is the
/// reboiler-temperature rich state.
#[test]
fn zero_efficiency_strips_nothing() {
    let result = Inputs {
        regeneration_efficiency: Some(0.0),
        ..Inputs::default()
    }
    .run()
    .expect("zero efficiency resolves");
    close(
        result.rich_loading,
        0.2222222222222222,
        1.0e-12,
        "rich loading",
    );
    close(
        result.lean_loading,
        0.2222222222222222,
        1.0e-12,
        "lean loading",
    );
    assert!(result.acid_gas_n.is_none());
    assert_eq!(result.reboiler_duty.value, 0.0);
    close(result.lean_amine_n, 100.0, 1.0e-12, "lean n");
    close(result.lean_amine_t.value, 393.15, 1.0e-12, "lean t");
}

/// `stripping_steam_mol_ratio = 0` removes only the stripping-steam term; an inlet hotter
/// than the reboiler zeroes only the sensible term.
#[test]
fn zero_stripping_ratio_and_reboiler_below_inlet() {
    let zero_ratio = Inputs {
        stripping_steam_mol_ratio: Some(0.0),
        lean_loading_target: None,
        ..Inputs::default()
    }
    .run()
    .expect("zero ratio resolves");
    close(
        zero_ratio.lean_loading,
        0.020611111111111136,
        1.0e-12,
        "lean loading",
    );
    close(
        zero_ratio.desorption_duty.value,
        169675.9111111111,
        1.0e-12,
        "desorption",
    );
    close(
        zero_ratio.sensible_duty.value,
        849561.6527999999,
        1.0e-12,
        "sensible",
    );
    assert_eq!(zero_ratio.stripping_duty.value, 0.0);
    close(
        zero_ratio.reboiler_duty.value,
        1019237.563911111,
        1.0e-12,
        "total",
    );
    close(
        zero_ratio.specific_reboiler_duty.value,
        6381710.286109548,
        1.0e-12,
        "specific",
    );

    let hot_inlet = Inputs {
        rich_amine_t: kelvins(400.0),
        lean_loading_target: None,
        reboiler_temperature: None,
        ..Inputs::default()
    }
    .run()
    .expect("hot inlet resolves");
    close(
        hot_inlet.desorption_duty.value,
        169675.9111111111,
        1.0e-12,
        "desorption",
    );
    assert_eq!(hot_inlet.sensible_duty.value, 0.0);
    close(
        hot_inlet.stripping_duty.value,
        221550.44999999998,
        1.0e-12,
        "stripping",
    );
    close(
        hot_inlet.reboiler_duty.value,
        391226.36111111107,
        1.0e-12,
        "total",
    );
    close(
        hot_inlet.specific_reboiler_duty.value,
        2449569.542275746,
        1.0e-12,
        "specific",
    );
}

/// `mapHeatType` is the trimmed uppercase prefix MEA, DEA, AMDEA, else MDEA.
#[test]
fn amine_type_maps_by_trimmed_prefix() {
    let families = [
        ("MEA", 288610.33777777775),
        ("  mea-low  ", 288610.33777777775),
        ("DEA", 244413.15),
        ("dea-blend", 244413.15),
        ("AMDEA", 175177.87833333336),
        (" amdea2 ", 175177.87833333336),
        ("MDEA", 169675.9111111111),
        ("other", 169675.9111111111),
    ];
    for (label, expected) in families {
        let result = Inputs {
            amine_type: Some(label),
            lean_loading_target: None,
            ..Inputs::default()
        }
        .run()
        .expect("the family resolves");
        close(result.desorption_duty.value, expected, 1.0e-12, label);
        close(
            result.sensible_duty.value,
            849561.6527999999,
            1.0e-12,
            "sensible",
        );
        close(
            result.stripping_duty.value,
            221550.44999999998,
            1.0e-12,
            "stripping",
        );
    }
}

/// The lean loading target is respected: a target above the rich loading leaves only the
/// small residual strip.
#[test]
fn target_above_rich_loading_leaves_a_small_strip() {
    let result = Inputs {
        rich_amine_z: vec![0.01, 0.80, 0.19],
        lean_loading_target: Some(0.05),
        reboiler_temperature: None,
        condenser_temperature: None,
        ..Inputs::default()
    }
    .run()
    .expect("the target state resolves");
    close(
        result.rich_loading,
        0.05263157894736842,
        1.0e-12,
        "rich loading",
    );
    close(
        result.lean_loading,
        0.05013157894736843,
        1.0e-12,
        "lean loading",
    );
    close(
        result.acid_gas_n.expect("acid"),
        0.05224999999999992,
        1.0e-12,
        "acid n",
    );
    close(
        result.desorption_duty.value,
        2381.9999999999964,
        1.0e-12,
        "desorption",
    );
    close(result.reboiler_duty.value, 860124.7374, 1.0e-12, "total");
    close(
        result.specific_reboiler_duty.value,
        411449425.32199675,
        1.0e-12,
        "specific",
    );
}

/// Without water, the acid overhead carries no water vapour and the acid composition is the
/// bare stripped CO2; the sensible duty is larger on the denser stream.
#[test]
fn missing_water_acid_overhead_has_no_water() {
    let result = Inputs {
        rich_amine_components: names(&["co2", "mdea"]),
        rich_amine_z: vec![0.04, 0.96],
        amine_type: None,
        amine_concentration_wt_pct: None,
        lean_loading_target: None,
        regeneration_efficiency: None,
        reboiler_temperature: None,
        condenser_temperature: None,
        stripping_steam_mol_ratio: None,
        ..Inputs::default()
    }
    .run()
    .expect("the water-free state resolves");
    close(
        result.rich_loading,
        0.041666666666666664,
        1.0e-12,
        "rich loading",
    );
    close(
        result.lean_loading,
        0.011583333333333334,
        1.0e-12,
        "lean loading",
    );
    close(result.lean_amine_n, 97.112, 1.0e-12, "lean n");
    let lean_z = &result.lean_amine_z;
    close(lean_z[0], 0.011450696103468163, 1.0e-12, "lean CO2");
    close(lean_z[1], 0.9885493038965318, 1.0e-12, "lean mdea");
    close(
        result.lean_amine_h.value,
        -80718.45207345542,
        2.0e-4,
        "lean h",
    );
    close(result.acid_gas_n.expect("acid"), 2.888, 1.0e-12, "acid n");
    let acid_z = result.acid_gas_z.expect("acid z");
    close(acid_z[0], 1.0, 1.0e-12, "acid CO2");
    close(acid_z[1], 0.0, 1.0e-12, "acid mdea");
    close(
        result.acid_gas_h.expect("acid h").value,
        1783.7551451780903,
        2.0e-4,
        "acid h",
    );
    close(
        result.desorption_duty.value,
        145458.93333333335,
        1.0e-12,
        "desorption",
    );
    close(
        result.sensible_duty.value,
        2648381.2416,
        1.0e-12,
        "sensible",
    );
    close(result.stripping_duty.value, 176312.4, 1.0e-12, "stripping");
    close(
        result.reboiler_duty.value,
        2970152.574933333,
        1.0e-12,
        "total",
    );
    close(
        result.specific_reboiler_duty.value,
        23368465.859035224,
        1.0e-12,
        "specific",
    );
}

/// Malformed feeds and non-positive stream states are refused.
#[test]
fn malformed_feeds_are_refused() {
    let cases = [
        Inputs {
            rich_amine_components: Vec::new(),
            ..Inputs::default()
        },
        Inputs {
            rich_amine_z: vec![0.5, 0.5],
            ..Inputs::default()
        },
        Inputs {
            rich_amine_n: f64::NAN,
            ..Inputs::default()
        },
        Inputs {
            rich_amine_p: pascals(0.0),
            ..Inputs::default()
        },
        Inputs {
            rich_amine_t: kelvins(0.0),
            ..Inputs::default()
        },
        Inputs {
            rich_amine_z: vec![-0.1, 0.9, 0.2],
            ..Inputs::default()
        },
    ];
    for (index, input) in cases.into_iter().enumerate() {
        assert!(input.run().is_err(), "case {index} should be refused");
    }
}
