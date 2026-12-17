//! The power-generation tables against `validation/neqsim/captures/powergeneration_probe.tsv`.

use azoth_core::units::watts;
use azoth_process::models::co2_tax_schedule::co2_tax_schedule;
use azoth_process::models::gas_turbine_best_fit::gas_turbine_best_fit;
use azoth_process::models::gas_turbine_catalog::gas_turbine_catalog;
use azoth_process::powergeneration::{
    co2_tax_rows, embedded_co2_tax_csv, embedded_gas_turbine_csv, gas_turbine_rows,
};

fn close(actual: f64, expected: f64, what: &str) {
    let error = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        error <= 1.0e-12,
        "{what}: {actual} against {expected}, relative error {error:.3e}"
    );
}

#[test]
fn the_catalog_entries_answer_every_getter() {
    let result = gas_turbine_catalog("LM2500").expect("known model");
    assert_eq!(result.model, "LM2500");
    assert_eq!(result.turbine_type, "AERODERIVATIVE");
    close(result.rated_power.value, 22_400_000.0, "rated power");
    close(result.rated_power_mw.value / 1.0e6, 22.4, "rated power MW");
    close(result.heat_rate_kj_per_kwh, 9700.0, "heat rate");
    close(result.iso_efficiency, 0.3711340206185567, "efficiency");
    close(result.exhaust_flow.value, 70.5, "exhaust flow");
    close(
        result.exhaust_temperature.value,
        818.15,
        "exhaust temperature",
    );
    close(result.nox_ppm_dle, 25.0, "NOx");
    close(result.mass.value / 1000.0, 4.6, "mass tonnes");
    assert_eq!(result.description, "Aeroderivative 22 MW single-shaft");

    let larger = gas_turbine_catalog("LM2500PLUS G4").expect("normalised model");
    assert_eq!(larger.model, "LM2500PLUS_G4");
    assert_eq!(larger.turbine_type, "AERODERIVATIVE");
    close(larger.rated_power.value, 32_000_000.0, "rated power");
}

#[test]
fn model_names_normalise_and_refuse_unknowns() {
    for name in ["lm2500", "  LM2500  "] {
        let result = gas_turbine_catalog(name).expect("normalised name");
        assert_eq!(result.model, "LM2500");
    }
    assert_eq!(
        gas_turbine_catalog("lm2500plus-g4")
            .expect("hyphenated name")
            .model,
        "LM2500PLUS_G4"
    );
    for name in ["", "   ", "NOT_A_TURBINE"] {
        assert!(gas_turbine_catalog(name).is_err(), "name {name:?}");
    }
}

#[test]
fn best_fit_matches_the_capture_and_keeps_the_tie_order() {
    let exact = gas_turbine_best_fit(watts(22_400_000.0), 1.0, false).expect("fit");
    assert_eq!(exact.model, "LM2500");
    let above = gas_turbine_best_fit(watts(22_400_001.0), 1.0, false).expect("fit");
    assert_eq!(above.model, "LM2500PLUS_G4");
    let tie = gas_turbine_best_fit(watts(22_400_000.0), 1.0, false).expect("fit");
    assert_eq!(tie.model, "LM2500");
    let below = gas_turbine_best_fit(watts(2_300_000.0), 1.0, false).expect("fit");
    assert_eq!(below.model, "CENTAUR_50");
}

#[test]
fn the_fallback_returns_the_largest_entry_and_no_fallback_refuses() {
    let above_max = gas_turbine_best_fit(watts(87_000_001.0), 1.0, true).expect("fallback");
    assert_eq!(above_max.model, "GE_6F_03");
    let zero = gas_turbine_best_fit(watts(0.0), 1.0, true).expect("fallback");
    assert_eq!(zero.model, "GE_6F_03");
    let negative = gas_turbine_best_fit(watts(-1.0), 1.0, true).expect("fallback");
    assert_eq!(negative.model, "GE_6F_03");
    let nan = gas_turbine_best_fit(watts(f64::NAN), 1.0, true).expect("fallback");
    assert_eq!(nan.model, "GE_6F_03");
    let infinity = gas_turbine_best_fit(watts(f64::INFINITY), 1.0, true).expect("fallback");
    assert_eq!(infinity.model, "GE_6F_03");

    assert!(gas_turbine_best_fit(watts(87_000_001.0), 1.0, false).is_err());
    assert!(gas_turbine_best_fit(watts(0.0), 1.0, false).is_err());
    assert!(gas_turbine_best_fit(watts(87_000_000.0), 0.0, false).is_err());
    assert!(gas_turbine_best_fit(watts(f64::NAN), 1.0, false).is_err());
}

#[test]
fn the_tax_schedule_interpolates_and_holds() {
    for (year, expected) in [
        (2018.0, 714.0),
        (2020.0, 714.0),
        (2030.0, 3150.0),
        (2031.0, 3220.0),
        (2040.0, 3850.0),
        (2042.0, 3850.0),
    ] {
        let result = co2_tax_schedule(year).expect("valid year");
        close(
            result.total_nok_per_tonne,
            expected,
            &format!("year {year}"),
        );
    }
    for year in [2030.5, f64::NAN, f64::INFINITY] {
        assert!(co2_tax_schedule(year).is_err(), "year {year}");
    }
}

#[test]
fn the_tables_are_complete_and_match_the_embedded_files() {
    assert_eq!(gas_turbine_rows().len(), 17);
    assert_eq!(co2_tax_rows().len(), 13);
    assert_eq!(
        embedded_gas_turbine_csv(),
        include_str!("../../../data/powergeneration/gas_turbine_catalog.csv")
    );
    assert_eq!(
        embedded_co2_tax_csv(),
        include_str!("../../../data/powergeneration/co2_tax_norway.csv")
    );
}
