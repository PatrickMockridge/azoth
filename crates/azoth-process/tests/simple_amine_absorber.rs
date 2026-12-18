//! `process.simple_amine_absorber`, against the PR rows of
//! `validation/neqsim/captures/amine_treating_probe.tsv`.

use azoth_core::WarningCode;
use azoth_core::units::{
    Length, MassDensity, MolarMass, Pressure, TemperatureInterval, ThermodynamicTemperature,
    Velocity, VolumeRate, cubic_meters_per_second, kelvin_intervals, kelvins,
    kilograms_per_cubic_meter, kilograms_per_mole, meters, meters_per_second, pascals,
};
use azoth_process::{SimpleAmineAbsorberResult, simple_amine_absorber};

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[derive(Default, Clone)]
struct Inputs {
    sour_gas_components: Vec<String>,
    sour_gas_n: Option<f64>,
    sour_gas_z: Option<Vec<f64>>,
    sour_gas_p: Option<Pressure>,
    sour_gas_t: Option<ThermodynamicTemperature>,
    lean_amine_components: Vec<String>,
    lean_amine_n: Option<f64>,
    lean_amine_z: Option<Vec<f64>>,
    lean_amine_p: Option<Pressure>,
    lean_amine_t: Option<ThermodynamicTemperature>,
    amine_concentration_wt_pct: Option<f64>,
    co2_removal_efficiency: Option<f64>,
    h2s_removal_efficiency: Option<f64>,
    foaming_design_margin: Option<f64>,
    max_packing_height_per_section: Option<Length>,
    lean_amine_loading: Option<f64>,
    approach_to_equilibrium: Option<f64>,
    amine_temperature_margin: Option<TemperatureInterval>,
    equilibrium_loading: Option<f64>,
    acid_gas_mol_flow: Option<f64>,
    amine_solution_density: Option<MassDensity>,
    amine_molar_mass: Option<MolarMass>,
    htu: Option<Length>,
    ntu: Option<f64>,
    gas_velocity: Option<Velocity>,
    gas_density: Option<MassDensity>,
    liquid_density: Option<MassDensity>,
    gas_feed_temperature: Option<ThermodynamicTemperature>,
    amine_inlet_temperature: Option<ThermodynamicTemperature>,
    design_gas_flow: Option<VolumeRate>,
    amine_type: Option<&'static str>,
}

impl Inputs {
    fn run(self) -> azoth_core::Result<SimpleAmineAbsorberResult> {
        simple_amine_absorber(
            &self.sour_gas_components,
            self.sour_gas_n,
            self.sour_gas_z.as_deref(),
            self.sour_gas_p,
            self.sour_gas_t,
            &self.lean_amine_components,
            self.lean_amine_n,
            self.lean_amine_z.as_deref(),
            self.lean_amine_p,
            self.lean_amine_t,
            self.amine_concentration_wt_pct,
            self.co2_removal_efficiency,
            self.h2s_removal_efficiency,
            self.foaming_design_margin,
            self.max_packing_height_per_section,
            self.lean_amine_loading,
            self.approach_to_equilibrium,
            self.amine_temperature_margin,
            self.equilibrium_loading,
            self.acid_gas_mol_flow,
            self.amine_solution_density,
            self.amine_molar_mass,
            self.htu,
            self.ntu,
            self.gas_velocity,
            self.gas_density,
            self.liquid_density,
            self.gas_feed_temperature,
            self.amine_inlet_temperature,
            self.design_gas_flow,
            self.amine_type,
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

fn full() -> Inputs {
    Inputs {
        sour_gas_components: names(&["methane", "co2", "h2s"]),
        sour_gas_n: Some(25.0),
        sour_gas_z: Some(vec![0.85, 0.10, 0.05]),
        sour_gas_p: Some(pascals(6.0e6)),
        sour_gas_t: Some(kelvins(308.15)),
        lean_amine_components: names(&["mdea", "water", "co2"]),
        lean_amine_n: Some(50.0),
        lean_amine_z: Some(vec![0.50, 0.495, 0.005]),
        lean_amine_p: Some(pascals(6.0e6)),
        lean_amine_t: Some(kelvins(315.15)),
        co2_removal_efficiency: Some(0.95),
        h2s_removal_efficiency: Some(0.99),
        amine_concentration_wt_pct: Some(50.0),
        foaming_design_margin: Some(0.20),
        max_packing_height_per_section: Some(meters(5.0)),
        lean_amine_loading: Some(0.01),
        approach_to_equilibrium: Some(0.70),
        amine_temperature_margin: Some(kelvin_intervals(6.0)),
        equilibrium_loading: Some(0.50),
        acid_gas_mol_flow: Some(10.0),
        amine_solution_density: Some(kilograms_per_cubic_meter(1050.0)),
        amine_molar_mass: Some(kilograms_per_mole(0.119)),
        htu: Some(meters(1.0)),
        ntu: Some(12.0),
        gas_velocity: Some(meters_per_second(2.0)),
        gas_density: Some(kilograms_per_cubic_meter(50.0)),
        liquid_density: Some(kilograms_per_cubic_meter(1050.0)),
        gas_feed_temperature: Some(kelvins(303.15)),
        amine_inlet_temperature: Some(kelvins(310.15)),
        design_gas_flow: Some(cubic_meters_per_second(100.0)),
        amine_type: None,
    }
}

/// `absorber_run_full_pr_screen`: the run and every screening call after it.
#[test]
fn the_full_pr_screen_matches_the_capture() {
    let result = full().run().expect("the full state resolves");
    assert_eq!(result.rich_amine_loading, 0.353);
    close(
        result.required_circulation_rate.value * 3600.0,
        23.79008746355685,
        1.0e-10,
        "circulation rate",
    );
    close(
        result.required_packing_height.value,
        12.0,
        1.0e-12,
        "height",
    );
    assert_eq!(result.number_of_packing_sections, 3);
    close(
        result.calculated_demister_k_factor.value,
        0.4472135954999579,
        1.0e-10,
        "demister K",
    );
    assert!(!result.demister_within_limit);
    assert!(result.amine_temperature_adequate);
    close(
        result.effective_gas_capacity.expect("present").value,
        120.0,
        1.0e-12,
        "effective capacity",
    );
    assert!(result.check_foaming_margin);
    assert_eq!(result.check_packing_height, Some(true));
    assert!(result.check_approach_to_equilibrium);
    assert_eq!(result.check_demister_kfactor, Some(false));
    assert!(result.check_amine_temperature);

    close(
        result.sweet_gas_n.expect("sweet"),
        21.3875,
        1.0e-12,
        "sweet n",
    );
    let sweet_z = result.sweet_gas_z.expect("sweet z");
    close(sweet_z[0], 0.9935710111046174, 1.0e-12, "sweet methane");
    close(sweet_z[1], 0.005844535359438926, 1.0e-12, "sweet CO2");
    close(sweet_z[2], 0.0005844535359438905, 1.0e-12, "sweet H2S");
    close(
        result.sweet_gas_p.expect("sweet p").value,
        6.0e6,
        1.0e-12,
        "sweet p",
    );
    close(
        result.sweet_gas_t.expect("sweet t").value,
        308.15,
        1.0e-12,
        "sweet t",
    );
    close(
        result.sweet_gas_h.expect("sweet h").value,
        211.1125711348728,
        2.0e-4,
        "sweet h",
    );

    close(
        result.rich_amine_n.expect("rich"),
        52.375,
        1.0e-12,
        "rich n",
    );
    let rich_z = result.rich_amine_z.expect("rich z");
    close(rich_z[0], 0.47732696897374716, 1.0e-12, "rich mdea");
    close(rich_z[1], 0.4725536992840096, 1.0e-12, "rich water");
    close(rich_z[2], 0.05011933174224344, 1.0e-12, "rich CO2");
    close(
        result.rich_amine_t.expect("rich t").value,
        315.15,
        1.0e-12,
        "rich t",
    );
    close(
        result.rich_amine_h.expect("rich h").value,
        -61003.45318995852,
        2.0e-4,
        "rich h",
    );
}

/// A fresh instance has the class's field initializers and its conditional design checks
/// absent until their inputs are stated.
#[test]
fn no_streams_publishes_the_class_defaults() {
    let result = Inputs::default().run().expect("defaults resolve");
    assert_eq!(result.rich_amine_loading, 0.0);
    assert_eq!(result.required_circulation_rate.value, 0.0);
    assert_eq!(result.required_packing_height.value, 0.0);
    assert_eq!(result.number_of_packing_sections, 1);
    assert_eq!(result.calculated_demister_k_factor.value, 0.0);
    assert!(result.demister_within_limit);
    assert!(!result.amine_temperature_adequate);
    assert!(result.effective_gas_capacity.is_none());
    assert!(result.check_foaming_margin);
    assert!(result.check_packing_height.is_none());
    assert!(result.check_approach_to_equilibrium);
    assert!(result.check_demister_kfactor.is_none());
    assert!(!result.check_amine_temperature);
    assert!(result.sweet_gas_n.is_none());
    assert!(result.rich_amine_n.is_none());
    assert!(
        result
            .warnings
            .iter()
            .all(|warning| warning.code == WarningCode::RangeCheckSkipped)
    );
}

/// A component list alone is an absent stream; the class's `null` stream is not an error.
#[test]
fn a_component_list_alone_is_an_absent_stream() {
    let result = Inputs {
        sour_gas_components: names(&["methane", "co2"]),
        lean_amine_components: names(&["mdea", "water"]),
        ..Inputs::default()
    }
    .run()
    .expect("absent streams resolve");
    assert!(result.sweet_gas_n.is_none());
    assert!(result.rich_amine_n.is_none());
}

/// The class setters clamp, and the port applies the same bounds to finite inputs.
#[test]
fn setter_clamps_are_applied() {
    let low = Inputs {
        amine_concentration_wt_pct: Some(5.0),
        foaming_design_margin: Some(2.0),
        approach_to_equilibrium: Some(0.0),
        lean_amine_loading: Some(-1.0),
        equilibrium_loading: Some(1.0),
        acid_gas_mol_flow: Some(10.0),
        amine_solution_density: Some(kilograms_per_cubic_meter(1050.0)),
        amine_molar_mass: Some(kilograms_per_mole(0.119)),
        design_gas_flow: Some(cubic_meters_per_second(100.0)),
        ..Inputs::default()
    }
    .run()
    .expect("clamped state resolves");
    // approach clamps 0 -> 0.1 and lean loading clamps -1 -> 0.
    close(low.rich_amine_loading, 0.1, 1.0e-12, "clamped rich loading");
    // concentration clamps 5 -> 10: 10 * 3600 / ((1050 * 0.10 / 0.119) * 0.1)
    close(
        low.required_circulation_rate.value * 3600.0,
        408.0,
        1.0e-9,
        "clamped concentration rate",
    );
    // foaming margin clamps 2.0 -> 0.5, so the effective capacity multiplies by 1.5.
    close(
        low.effective_gas_capacity.expect("present").value,
        150.0,
        1.0e-12,
        "clamped foaming capacity",
    );
    assert!(low.check_foaming_margin);

    let negative = Inputs {
        foaming_design_margin: Some(-1.0),
        design_gas_flow: Some(cubic_meters_per_second(100.0)),
        ..Inputs::default()
    }
    .run()
    .expect("negative margin clamps to zero");
    close(
        negative.effective_gas_capacity.expect("present").value,
        100.0,
        1.0e-12,
        "zero margin capacity",
    );
    assert!(!negative.check_foaming_margin);
}

/// The missing-component warning branches fire in CO2-then-H2S order and the rich clone is
/// unchanged because neither component can be added.
#[test]
fn missing_acid_components_warn_in_order() {
    let result = Inputs {
        sour_gas_components: names(&["methane", "co2", "h2s"]),
        sour_gas_n: Some(25.0),
        sour_gas_z: Some(vec![0.85, 0.10, 0.05]),
        sour_gas_p: Some(pascals(6.0e6)),
        sour_gas_t: Some(kelvins(308.15)),
        lean_amine_components: names(&["mea", "water"]),
        lean_amine_n: Some(50.0),
        lean_amine_z: Some(vec![0.50, 0.50]),
        lean_amine_p: Some(pascals(6.0e6)),
        lean_amine_t: Some(kelvins(315.15)),
        co2_removal_efficiency: Some(0.95),
        h2s_removal_efficiency: Some(0.99),
        ..Inputs::default()
    }
    .run()
    .expect("the missing-component state resolves");
    let manual: Vec<_> = result
        .warnings
        .iter()
        .filter(|warning| warning.code == WarningCode::OutOfValidRange)
        .collect();
    assert_eq!(manual.len(), 2);
    assert!(manual[0].message.contains("CO2"));
    assert!(manual[0].field.is_none());
    assert!(manual[1].message.contains("H2S"));
    assert!(manual[1].field.is_none());
    let rich_z = result.rich_amine_z.expect("rich z");
    close(rich_z[0], 0.5, 1.0e-12, "rich mea");
    close(rich_z[1], 0.5, 1.0e-12, "rich water");
    close(
        result.rich_amine_h.expect("rich h").value,
        -52135.77070523931,
        2.0e-4,
        "rich h",
    );
    close(
        result.sweet_gas_n.expect("sweet"),
        21.3875,
        1.0e-12,
        "sweet n",
    );
}

/// `run` with no sour gas leaves the lean clone as the rich outlet; with a sour gas but no
/// lean stream only the sweet gas is present.
#[test]
fn stream_branches_follow_the_class() {
    let lean_only = Inputs {
        lean_amine_components: names(&["mdea", "water", "co2"]),
        lean_amine_n: Some(50.0),
        lean_amine_z: Some(vec![0.50, 0.495, 0.005]),
        lean_amine_p: Some(pascals(6.0e6)),
        lean_amine_t: Some(kelvins(315.15)),
        ..Inputs::default()
    }
    .run()
    .expect("lean-only resolves");
    assert!(lean_only.sweet_gas_n.is_none());
    close(
        lean_only.rich_amine_n.expect("rich"),
        50.0,
        1.0e-9,
        "lean n",
    );
    let lean_z = lean_only.rich_amine_z.expect("rich z");
    close(lean_z[0], 0.5, 1.0e-12, "lean mdea");
    close(lean_z[1], 0.495, 1.0e-12, "lean water");
    close(lean_z[2], 0.005, 1.0e-12, "lean CO2");
    close(
        lean_only.rich_amine_h.expect("rich h").value,
        -63669.15245031292,
        2.0e-4,
        "rich h",
    );

    let gas_only = Inputs {
        sour_gas_components: names(&["methane", "co2"]),
        sour_gas_n: Some(20.0),
        sour_gas_z: Some(vec![0.90, 0.10]),
        sour_gas_p: Some(pascals(7.0e6)),
        sour_gas_t: Some(kelvins(313.15)),
        co2_removal_efficiency: Some(0.90),
        ..Inputs::default()
    }
    .run()
    .expect("gas-only resolves");
    assert!(gas_only.rich_amine_n.is_none());
    close(
        gas_only.sweet_gas_n.expect("sweet"),
        18.2,
        1.0e-12,
        "sweet n",
    );
}

/// A pure-CO2 gas at efficiency 1 leaves a zero-total sweet outlet, reported absent.
#[test]
fn a_zero_total_sweet_outlet_is_absent() {
    let result = Inputs {
        sour_gas_components: names(&["co2"]),
        sour_gas_n: Some(10.0),
        sour_gas_z: Some(vec![1.0]),
        sour_gas_p: Some(pascals(3.0e6)),
        sour_gas_t: Some(kelvins(313.15)),
        co2_removal_efficiency: Some(1.0),
        ..Inputs::default()
    }
    .run()
    .expect("the zero-total outlet resolves");
    assert!(result.sweet_gas_n.is_none());
    assert!(result.sweet_gas_z.is_none());
    assert!(result.rich_amine_n.is_none());
}

/// Partial screening and stream groups are refused rather than silently defaulted.
#[test]
fn partial_groups_are_refused() {
    let cases = [
        Inputs {
            acid_gas_mol_flow: Some(10.0),
            ..Inputs::default()
        },
        Inputs {
            htu: Some(meters(1.0)),
            ..Inputs::default()
        },
        Inputs {
            gas_velocity: Some(meters_per_second(2.0)),
            ..Inputs::default()
        },
        Inputs {
            gas_feed_temperature: Some(kelvins(303.15)),
            ..Inputs::default()
        },
        Inputs {
            sour_gas_components: names(&["methane", "co2"]),
            sour_gas_n: Some(10.0),
            sour_gas_p: Some(pascals(1.0e5)),
            sour_gas_t: Some(kelvins(300.0)),
            ..Inputs::default()
        },
        Inputs {
            sour_gas_components: names(&["methane", "co2"]),
            sour_gas_n: Some(10.0),
            sour_gas_z: Some(vec![1.0]),
            sour_gas_p: Some(pascals(1.0e5)),
            sour_gas_t: Some(kelvins(300.0)),
            ..Inputs::default()
        },
        Inputs {
            max_packing_height_per_section: Some(meters(0.0)),
            ..Inputs::default()
        },
        Inputs {
            gas_velocity: Some(meters_per_second(2.0)),
            gas_density: Some(kilograms_per_cubic_meter(50.0)),
            liquid_density: Some(kilograms_per_cubic_meter(-1.0)),
            ..Inputs::default()
        },
        Inputs {
            equilibrium_loading: Some(f64::NAN),
            ..Inputs::default()
        },
    ];
    for (index, input) in cases.into_iter().enumerate() {
        assert!(input.run().is_err(), "case {index} should be refused");
    }
}

/// `calcRequiredCirculationRate` carries a negative finite acid-gas flow and its guards
/// return zero without publishing a rate.
#[test]
fn circulation_guard_and_negative_flow() {
    let base = Inputs {
        equilibrium_loading: Some(0.50),
        lean_amine_loading: Some(0.01),
        approach_to_equilibrium: Some(0.70),
        acid_gas_mol_flow: Some(-10.0),
        amine_solution_density: Some(kilograms_per_cubic_meter(1050.0)),
        amine_molar_mass: Some(kilograms_per_mole(0.119)),
        ..Inputs::default()
    };
    let negative = base.clone().run().expect("negative flow resolves");
    close(
        negative.required_circulation_rate.value * 3600.0,
        -23.79008746355685,
        1.0e-10,
        "negative circulation rate",
    );

    let no_driving_force = Inputs {
        equilibrium_loading: Some(0.01),
        ..base.clone()
    }
    .run()
    .expect("zero net loading resolves");
    assert_eq!(no_driving_force.required_circulation_rate.value, 0.0);

    let zero_density = Inputs {
        amine_solution_density: Some(kilograms_per_cubic_meter(0.0)),
        ..base.clone()
    }
    .run()
    .expect("zero density resolves");
    assert_eq!(zero_density.required_circulation_rate.value, 0.0);

    let zero_molar_mass = Inputs {
        amine_molar_mass: Some(kilograms_per_mole(0.0)),
        ..base
    }
    .run()
    .expect("zero molar mass resolves");
    assert_eq!(zero_molar_mass.required_circulation_rate.value, 0.0);
}

/// `calcPackingHeight`'s signed ceil-and-clamp and `calcDemisterKFactor`'s density guard.
#[test]
fn packing_and_demister_guards() {
    let three = Inputs {
        htu: Some(meters(1.0)),
        ntu: Some(12.0),
        max_packing_height_per_section: Some(meters(5.0)),
        ..Inputs::default()
    }
    .run()
    .expect("packing resolves");
    assert_eq!(three.number_of_packing_sections, 3);
    assert_eq!(three.check_packing_height, Some(true));

    let negative_height = Inputs {
        htu: Some(meters(-1.0)),
        ntu: Some(12.0),
        ..Inputs::default()
    }
    .run()
    .expect("negative height resolves");
    close(
        negative_height.required_packing_height.value,
        -12.0,
        1.0e-12,
        "signed height",
    );
    assert_eq!(negative_height.number_of_packing_sections, 1);
    assert!(negative_height.check_packing_height.is_none());

    let guarded = Inputs {
        gas_velocity: Some(meters_per_second(2.0)),
        gas_density: Some(kilograms_per_cubic_meter(50.0)),
        liquid_density: Some(kilograms_per_cubic_meter(40.0)),
        ..Inputs::default()
    }
    .run()
    .expect("demister guard resolves");
    assert_eq!(guarded.calculated_demister_k_factor.value, 0.0);
    assert!(guarded.demister_within_limit);
    assert!(guarded.check_demister_kfactor.is_none());

    let adequate = Inputs {
        gas_feed_temperature: Some(kelvins(303.15)),
        amine_inlet_temperature: Some(kelvins(310.15)),
        amine_temperature_margin: Some(kelvin_intervals(6.0)),
        ..Inputs::default()
    }
    .run()
    .expect("margin resolves");
    assert!(adequate.amine_temperature_adequate);
    assert!(adequate.check_amine_temperature);

    let inadequate = Inputs {
        gas_feed_temperature: Some(kelvins(303.15)),
        amine_inlet_temperature: Some(kelvins(310.15)),
        amine_temperature_margin: Some(kelvin_intervals(7.5)),
        ..Inputs::default()
    }
    .run()
    .expect("margin resolves");
    assert!(!inadequate.amine_temperature_adequate);
    assert!(!inadequate.check_amine_temperature);
}

/// The two-feed run reports the overall rich loading and the design circulation, and a later
/// configuration with no matching amine clears both (PR #6043).
#[test]
fn a_two_feed_run_computes_loading_and_circulation() {
    let inputs = Inputs {
        sour_gas_components: names(&["methane", "co2"]),
        sour_gas_n: Some(1592.6392038332917),
        sour_gas_z: Some(vec![0.95, 0.05]),
        sour_gas_p: Some(pascals(6.0e6)),
        sour_gas_t: Some(kelvins(313.15)),
        lean_amine_components: names(&["co2", "water", "mdea"]),
        lean_amine_n: Some(1350.681593177322),
        lean_amine_z: Some(vec![0.0042, 0.87, 0.1258]),
        lean_amine_p: Some(pascals(6.0e6)),
        lean_amine_t: Some(kelvins(313.15)),
        co2_removal_efficiency: Some(0.99),
        lean_amine_loading: Some(0.033),
        ..Inputs::default()
    };
    let result = inputs.clone().run().expect("the two-feed run resolves");
    close(
        result.rich_amine_loading,
        0.4973553426064768,
        1.0e-10,
        "rich loading",
    );
    assert!(result.required_circulation_rate.value > 0.0);

    let no_amine = Inputs {
        amine_type: Some("DEA"),
        ..inputs
    }
    .run()
    .expect("the absent amine clears the design");
    assert_eq!(no_amine.rich_amine_loading, 0.0);
    assert_eq!(no_amine.required_circulation_rate.value, 0.0);
}
