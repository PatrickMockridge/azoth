//! `process.lng_heat_exchanger` against its recorded capture and its closed forms.
//!
//! The full scenarios are the spec cases against
//! `validation/neqsim/captures/lng_heat_exchanger_probe.tsv`; these tests pin the basic
//! run, the fin geometry's closed forms, the sizing algebra, the cool-down's first step,
//! the strict mercury and freeze thresholds and the refusals.

use azoth_process::models::lng_heat_exchanger::{
    LngHeatExchangerResult, LngStream, lng_heat_exchanger,
};

const COMPONENTS: [&str; 5] = ["nitrogen", "CO2", "methane", "ethane", "propane"];

fn components() -> Vec<String> {
    COMPONENTS.iter().map(|name| (*name).to_string()).collect()
}

fn hot() -> Vec<f64> {
    vec![0.02, 0.0, 0.90, 0.05, 0.03]
}

fn cold() -> Vec<f64> {
    vec![0.0, 0.0, 0.40, 0.30, 0.30]
}

fn stream(inlet_t: f64, inlet_p: f64, mass_flow: f64) -> LngStream {
    LngStream {
        inlet_t,
        inlet_p,
        mass_flow,
        ..LngStream::default()
    }
}

#[allow(clippy::too_many_arguments)] // one per declared input
fn run(
    streams: &[LngStream],
    zones: Option<f64>,
    approach: Option<f64>,
    reference: Option<f64>,
    core_length: Option<f64>,
    core_thermal_mass: Option<f64>,
    mercury: Option<f64>,
) -> azoth_core::Result<LngHeatExchangerResult> {
    lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold()],
        streams,
        zones,
        approach,
        reference,
        None,
        None,
        None,
        None,
        None,
        None,
        core_length,
        None,
        None,
        core_thermal_mass,
        None,
        None,
        None,
        None,
        None,
        None,
        mercury,
    )
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let error = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        error <= tolerance,
        "{what}: {actual} against {expected}, relative error {error:.3e} > {tolerance:.3e}"
    );
}

#[test]
fn the_basic_run_matches_the_capture() {
    let streams = [
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let result = run(&streams, Some(10.0), None, None, None, None, None)
        .expect("the two-stream run resolves");
    assert_eq!(result.solver_status, "CONVERGED");
    close(result.duty, 4_233_191.501_139_542, 1e-3, "duty");
    close(result.pinch, 5.000_000_999_999_997_5, 1e-3, "pinch");
    close(result.mita, 5.000_000_999_999_997_5, 1e-3, "mita");
    close(result.ua, 840_414.961_281_743_5, 1e-3, "UA");
    close(
        result.outlet_temperatures[0],
        273.15 - 27.925_768_808_467_858,
        1e-3,
        "hot outlet",
    );
    close(
        result.outlet_temperatures[1],
        273.15 + 24.999_999_000_000_003,
        1e-3,
        "cold outlet",
    );
    close(
        result.second_law_efficiency,
        0.792_159_598_150_884_8,
        1e-3,
        "second law",
    );
    close(
        result.total_exergy_destruction,
        289_210.342_884_978_16,
        1e-3,
        "exergy",
    );
    assert_eq!(result.ua_per_zone.len(), 10);
    assert!(!result.has_freeze_out_risk);
    assert!(!result.thermal_stress_warning);
    assert!(
        (result.mita_zone_index - 9.0).abs() < 0.5,
        "{}",
        result.mita_zone_index
    );
}

#[test]
fn the_fin_forms_and_drop_match_the_capture() {
    let streams = [
        LngStream {
            fin_enabled: true,
            ..stream(303.15, 5.0e6, 100_000.0 / 3600.0)
        },
        LngStream {
            fin_enabled: true,
            ..stream(240.15, 3.0e5, 150_000.0 / 3600.0)
        },
    ];
    let result = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold()],
        &streams,
        Some(10.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(6.0),
        Some(1.2),
        Some(1.2),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the fin run resolves");
    close(
        result.stream_results[0].j_factor,
        0.007_416_321_329_785_42,
        5e-2,
        "j0",
    );
    close(
        result.stream_results[1].j_factor,
        0.005_205_227_057_784_067,
        5e-2,
        "j1",
    );
    close(
        result.stream_results[0].computed_dp / 1.0e5,
        0.075_113_919_978_688_67,
        4e-1,
        "dp0",
    );
    close(
        result.stream_results[1].computed_dp / 1.0e5,
        1.147_037_890_170_117_5,
        4e-1,
        "dp1",
    );
}

#[test]
fn the_sizing_and_cooldown_match_the_capture() {
    let streams = [
        LngStream {
            fin_enabled: true,
            ..stream(303.15, 5.0e6, 100_000.0 / 3600.0)
        },
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let result = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold()],
        &streams,
        Some(10.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(true),
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the sizing run resolves");
    close(
        result.core_length,
        3.976_577_816_955_732,
        1e-3,
        "core length",
    );
    close(
        result.core_weight,
        1_430.572_451_226_092_4,
        1e-3,
        "core weight",
    );
    assert_eq!(result.core_layers, 87.0);
    close(
        result.core_thermal_mass,
        1_430.572_451_226_092_4 * 0.9e3,
        1e-3,
        "thermal mass",
    );

    let streams = [
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let cool = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold()],
        &streams,
        Some(10.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(4.5e6),
        None,
        None,
        Some(123.15),
        Some(293.15),
        Some(100.0),
        Some(86_400.0),
        None,
    )
    .expect("the cool-down resolves");
    assert_eq!(cool.core_thermal_mass, 4.5e6);
    assert_eq!(cool.transient_points.len(), 2);
    close(
        cool.transient_points[1].duty,
        142_845.798_773_543 * 1000.0,
        1e-3,
        "cool-down duty",
    );
    close(
        cool.transient_points[1].metal_temperature,
        -27_406.393_364_520_26 + 273.15,
        1e-3,
        "cool-down metal",
    );
}

#[test]
fn the_flags_are_strict() {
    let streams = [
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let safe =
        run(&streams, Some(5.0), None, None, None, None, Some(10.0)).expect("10 ppb resolves");
    assert!(!safe.mercury_risk_present);
    let risky = run(&streams, Some(5.0), None, None, None, None, Some(10.000_1))
        .expect("10.0001 ppb resolves");
    assert!(risky.mercury_risk_present);
    assert!(risky.mercury_risk_message.starts_with("CRITICAL"));

    // Without a core length the class computes no gradient and raises no warning.
    let mild = run(&streams, Some(10.0), None, None, None, None, None).expect("no core resolves");
    assert!(!mild.thermal_stress_warning);
    let streams = [
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let tight = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold()],
        &streams,
        Some(10.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(0.1),
        Some(6.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the tight gradient resolves");
    assert!(tight.thermal_stress_warning);
}

#[test]
fn the_refusals() {
    let two = [
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
    ];
    let error = run(&two[..1], Some(10.0), None, None, None, None, None)
        .expect_err("one stream is not a heat exchanger");
    assert!(error.to_string().contains("two streams"));

    let mut three = vec![
        stream(303.15, 5.0e6, 100_000.0 / 3600.0),
        stream(240.15, 3.0e5, 150_000.0 / 3600.0),
        stream(250.15, 3.0e5, 100_000.0 / 3600.0),
    ];
    let error = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold(), cold()],
        &three,
        Some(10.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("three unknown outlets are refused");
    assert!(error.to_string().contains("at most two"));

    three[0].outlet_t = Some(250.0);
    three[1].outlet_t = Some(250.0);
    let error = lng_heat_exchanger(
        &components(),
        "srk",
        &[hot(), cold(), cold()],
        &three,
        Some(0.0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect_err("zero zones is refused");
    assert!(error.to_string().contains("at least one"));

    let mut bad = two.clone();
    bad[0].fin_enabled = false;
    bad[0].fin_height = Some(0.01);
    let error = run(&bad, Some(10.0), None, None, None, None, None)
        .expect_err("fin fields without fin_enabled are refused");
    assert!(error.to_string().contains("fin_enabled"));
}
