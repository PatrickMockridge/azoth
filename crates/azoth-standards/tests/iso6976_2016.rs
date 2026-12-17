//! `standards.iso6976_2016` against the pinned NeqSim capture.

use azoth_core::units::kelvins;
use azoth_standards::iso6976;
use azoth_standards::iso6976_2016;
use azoth_standards::iso6976_constants::embedded_csv_2016;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_string()).collect()
}

fn test_gas() -> (Vec<String>, Vec<f64>) {
    (
        names(&["methane", "ethane", "nitrogen", "CO2"]),
        vec![
            0.947_776_716_577_007_1,
            0.026_056_716_943_172_19,
            0.010_511_990_382_062_793,
            0.015_654_576_097_757_95,
        ],
    )
}

#[test]
fn the_test_gas_matches_the_capture_at_all_reference_pairs() {
    let (components, z) = test_gas();

    let at_0_15 = iso6976_2016(&components, &z, kelvins(273.15), kelvins(288.7))
        .expect("the test gas has rows in the 2016 table");
    assert!((at_0_15.molar_mass.value - 0.01697159718679405).abs() < 1e-15);
    assert!((at_0_15.compression_factor.value - 0.9974581843581334).abs() < 1e-15);
    assert!((at_0_15.relative_density.value - 0.5870771657884608).abs() < 1e-15);
    assert!((at_0_15.density_ideal.value - 0.7571884226206144).abs() < 1e-15);
    assert!((at_0_15.density_real.value - 0.759117960526703).abs() < 1e-15);
    assert!((at_0_15.superior_calorific_value.value - 885607.1870279902).abs() < 1e-9);
    assert!((at_0_15.inferior_calorific_value.value - 798001.5114991105).abs() < 1e-9);

    let at_60f = iso6976_2016(&components, &z, kelvins(288.7), kelvins(288.7))
        .expect("60 F is in the 2016 table");
    assert!((at_60f.compression_factor.value - 0.9979032915991916).abs() < 1e-15);
    assert!((at_60f.relative_density.value - 0.5869221669165331).abs() < 1e-15);
    assert!((at_60f.density_ideal.value - 0.7164046333177029).abs() < 1e-15);
    assert!((at_60f.density_real.value - 0.717909880996211).abs() < 1e-15);

    let at_15_25 = iso6976_2016(&components, &z, kelvins(288.15), kelvins(298.15))
        .expect("15/25 C is in the 2016 table");
    assert!((at_15_25.compression_factor.value - 0.9978890055467821).abs() < 1e-15);
    assert!((at_15_25.relative_density.value - 0.5869270464659929).abs() < 1e-15);
    assert!((at_15_25.superior_calorific_value.value - 884737.4458151903).abs() < 1e-9);
    assert!((at_15_25.inferior_calorific_value.value - 797911.2608183993).abs() < 1e-9);

    let at_20_25 = iso6976_2016(&components, &z, kelvins(293.15), kelvins(298.15))
        .expect("20/25 C is in the 2016 table");
    assert!((at_20_25.compression_factor.value - 0.9980149082808805).abs() < 1e-15);
    assert!((at_20_25.relative_density.value - 0.5868823583033496).abs() < 1e-15);
}

#[test]
fn the_2016_revision_is_its_own_table_and_constants() {
    let components = names(&["methane"]);
    let z = [1.0];
    let old = iso6976(&components, &z, kelvins(288.15), kelvins(298.15)).expect("1995 methane");
    let new =
        iso6976_2016(&components, &z, kelvins(288.15), kelvins(298.15)).expect("2016 methane");

    assert!((old.molar_mass.value - 0.016043).abs() < 1e-15);
    assert!((new.molar_mass.value - 0.01604246).abs() < 1e-15);
    assert!(new.superior_calorific_value.value != old.superior_calorific_value.value);
    assert!(new.compression_factor.value != old.compression_factor.value);

    let old_60f = iso6976(&components, &z, kelvins(288.7), kelvins(288.7)).expect("1995 60 F");
    let new_60f = iso6976_2016(&components, &z, kelvins(288.7), kelvins(288.7)).expect("2016 60 F");
    assert!(new_60f.compression_factor.value != old_60f.compression_factor.value);
}

#[test]
fn an_unknown_component_and_unsupported_references_are_refused() {
    let components = names(&["propene"]);
    assert!(
        iso6976_2016(&components, &[1.0], kelvins(288.15), kelvins(298.15)).is_err(),
        "propene is not a 2016 table name"
    );

    let methane = names(&["methane"]);
    assert!(
        iso6976_2016(&methane, &[1.0], kelvins(298.15), kelvins(298.15)).is_err(),
        "25 C is not a volumetric reference"
    );
    assert!(
        iso6976_2016(&methane, &[1.0], kelvins(288.15), kelvins(303.15)).is_err(),
        "30 C is not an energy reference"
    );
    assert!(
        iso6976_2016(&methane, &[-0.1], kelvins(288.15), kelvins(298.15)).is_err(),
        "a negative mole fraction is refused"
    );
}

#[test]
fn the_compiled_table_is_the_file_python_reads() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/standards/iso6976_2016.csv");
    let on_disk = std::fs::read_to_string(path).expect("the compiled 2016 table");
    assert_eq!(embedded_csv_2016(), on_disk);
    assert_eq!(on_disk.lines().count(), 41);
}
