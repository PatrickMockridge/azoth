use azoth_eos::Cubic;
use azoth_reactions::reactive_ph_flash::reactive_ph_flash;
use azoth_reactions::reactive_ps_flash::reactive_ps_flash;

#[test]
fn wgs_ps_matches_capture() {
    let components: Vec<String> = ["CO", "water", "CO2", "hydrogen"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let result = reactive_ps_flash(
        &components,
        Cubic::Srk,
        500.0,
        1.0e5,
        &[0.25; 4],
        36.87564406709486,
        2,
    )
    .expect("the PS flash runs");
    assert!(result.converged);
    assert!(
        (result.temperature - 600.0000125181599).abs() < 1.0e-3,
        "temperature {}",
        result.temperature
    );
}

#[test]
fn nr0_ps_methane_water_delegates() {
    let components: Vec<String> = ["methane", "water"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let result = reactive_ps_flash(
        &components,
        Cubic::Srk,
        280.0,
        5.0e6,
        &[0.5, 0.5],
        -77.08629682250098,
        2,
    )
    .expect("the PS flash runs");
    assert_eq!(result.outer_iterations, 1);
    assert_eq!(result.total_inner_iterations, 0);
    assert!(
        (result.temperature - 300.00000000001376).abs() < 1.0e-4,
        "temperature {}",
        result.temperature
    );
}

#[test]
fn nr0_ph_methane_water_delegates() {
    let components: Vec<String> = ["methane", "water"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let result = reactive_ph_flash(
        &components,
        Cubic::Srk,
        280.0,
        5.0e6,
        &[0.5, 0.5],
        -181245.62248283735,
        2,
    )
    .expect("the PH flash runs");
    assert_eq!(result.outer_iterations, 1);
    assert_eq!(result.total_inner_iterations, 0);
    assert!(
        (result.temperature - 300.0).abs() < 1.0e-4,
        "temperature {}",
        result.temperature
    );
}
