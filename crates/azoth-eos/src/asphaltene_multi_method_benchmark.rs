//! `eos.asphaltene_multi_method_benchmark` - the screening methods side by side.
//!
//! NeqSim's `AsphalteneMultiMethodBenchmark`: De Boer, the SARA index, the refractive
//! index, Flory-Huggins and their agreement, error statistics and the seven hard-coded
//! literature cases. Spec: `specs/models/eos/asphaltene_multi_method_benchmark.toml`.
//! Oracle: `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! **The class's CPA-EOS and Pedersen-cubic arms are outside this id.** They need a
//! caller-supplied `SystemSrkCPAstatoil` and a multiphase L-L sweep, and
//! `PedersenAsphalteneCharacterization`'s re-characterisation; the four screening arms
//! below need neither, and the class runs whichever arms its inputs support. The JSON,
//! the comparison table and the wall-clock timing are presentation.

use azoth_core::units::{MassDensity, Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::bubble_pressure::bubble_pressure;
use crate::databank;
use crate::de_boer_asphaltene_screening::de_boer_asphaltene_screening;
use crate::flory_huggins::{
    Config, onset_pressures, oil_state, precipitated_mass_fraction,
};
use crate::model_gen;
use crate::refractive_index_from_density::refractive_index_from_density;
use crate::refractive_index_onset_from_sara::refractive_index_onset_from_sara;
use crate::refractive_index_stability::refractive_index_stability;
use crate::results::{
    AsphalteneBenchmarkResult, BenchmarkAgreementRow, BenchmarkConsensus, BenchmarkCurveRow,
    BenchmarkMethod, BenchmarkMethodRow, LiteratureCaseRow, RiStability,
};

/// The class's Flory-Huggins onset threshold.
const FH_ONSET_THRESHOLD: f64 = 0.001;

/// The class's Flory-Huggins scan step, bar.
const FH_STEP_BAR: f64 = 2.0;

/// The class's Flory-Huggins bisection tolerance, bar.
const FH_TOLERANCE_BAR: f64 = 1.0e-3;

/// The class's Flory-Huggins curve's lowest pressure, bara.
const FH_CURVE_MINIMUM_BAR: f64 = 10.0;

/// The class's Flory-Huggins curve's point count.
const FH_CURVE_POINTS: usize = 30;

/// NeqSim's pressure unit.
const BARA: f64 = 1.0e5;

/// The class's De Boer risk names, `evaluateRisk().name()`.
fn de_boer_name(risk: crate::results::DeBoerRisk) -> &'static str {
    match risk {
        crate::results::DeBoerRisk::NoProblem => "NO_PROBLEM",
        crate::results::DeBoerRisk::SlightProblem => "SLIGHT_PROBLEM",
        crate::results::DeBoerRisk::ModerateProblem => "MODERATE_PROBLEM",
        crate::results::DeBoerRisk::SevereProblem => "SEVERE_PROBLEM",
    }
}

/// The class's refractive-index risk names, `evaluateStability().name()`.
fn ri_name(stability: RiStability) -> &'static str {
    match stability {
        RiStability::VeryStable => "VERY_STABLE",
        RiStability::Stable => "STABLE",
        RiStability::Marginal => "MARGINAL",
        RiStability::Unstable => "UNSTABLE",
        RiStability::HighlyUnstable => "HIGHLY_UNSTABLE",
    }
}

/// The benchmark's SARA bands, its own rather than the analyzer's five.
fn sara_band(cii: f64) -> &'static str {
    if cii < 0.7 {
        "STABLE"
    } else if cii < 0.9 {
        "MODERATE_RISK"
    } else {
        "HIGH_RISK"
    }
}

/// The class's `configureFromAPIGravity`.
fn configure_from_api(mut config: Config, api: f64) -> Config {
    let molar_mass = (7270.0 * (-0.0645 * api).exp()).clamp(400.0, 3000.0);
    let delta = (19.0 + 0.06 * api).clamp(19.5, 23.0);
    config.asphaltene_molar_mass = molar_mass;
    config.delta_asphaltene = delta;
    config.delta_temperature_coefficient = 0.0;
    config.delta_reference_temperature = 298.15;
    config.asphaltene_density = 1100.0;
    config.asphalt_molar_volume_cm3 = molar_mass / 1100.0 * 1000.0;
    config
}

/// The class's `configureFromSARA`.
fn configure_from_sara(
    mut config: Config,
    saturates: f64,
    aromatics: f64,
    resins: f64,
    asphaltenes: f64,
) -> Config {
    let base = config.delta_asphaltene;
    config.asphaltene_mass_fraction = asphaltenes;
    let mut factor = 1.0;
    let ratio = if asphaltenes > 0.001 {
        resins / asphaltenes
    } else {
        3.0
    };
    if ratio > 5.0 {
        factor *= 0.97;
    } else if ratio > 3.0 {
        factor *= 0.98;
    } else if ratio < 1.0 {
        factor *= 1.02;
    }
    let sat_fraction = saturates / (saturates + aromatics + 1.0e-10);
    if sat_fraction > 0.75 {
        factor *= 1.01;
    }
    config.delta_asphaltene = base * factor;
    config
}

/// The class's `calibrateCorrelation`: a heuristic prior that widens `delta_L`'s slope so
/// the onset sits `0.35 MPa^0.5` inside the solubility limit.
fn calibrate(
    mut config: Config,
    mixture: &crate::mixture::Mixture,
    temperature: f64,
    pressure: f64,
    z: &[f64],
) -> Result<Config> {
    let mut state = oil_state(mixture, temperature, pressure, z, &config)?;
    if state.density < 300.0 || state.density > 1200.0 {
        return Ok(config);
    }
    let delta_asphaltene = config.delta_asphaltene_at(temperature);
    let mut low = 0.0;
    let mut high = 15.0;
    state.delta_l = delta_asphaltene - high;
    if precipitated_mass_fraction(&state, temperature, &config)? <= 0.0 {
        return Ok(config);
    }
    for _ in 0..100 {
        if high - low <= 1.0e-8 {
            break;
        }
        let middle = 0.5 * (low + high);
        state.delta_l = delta_asphaltene - middle;
        if precipitated_mass_fraction(&state, temperature, &config)? > 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    let onset_gap = 0.5 * (low + high);
    let target_gap = onset_gap - 0.35;
    let calibrated = (delta_asphaltene - target_gap - config.delta_rho_b) / state.density;
    if calibrated > 0.005 && calibrated < 0.10 {
        config.delta_rho_a = calibrated;
    }
    Ok(config)
}

/// Whether two risk strings are in the class's broad agreement.
fn risks_agree(first: &str, second: &str) -> bool {
    let stable = |risk: &str| {
        risk.contains("STABLE") || risk == "NO_PROBLEM" || risk == "VERY_STABLE"
    };
    let problem = |risk: &str| {
        risk.contains("HIGH") || risk.contains("SEVERE") || risk.contains("UNSTABLE")
    };
    stable(first) == stable(second) || problem(first) == problem(second)
}

/// The seven literature cases, `getLiteratureCases`.
fn literature_cases() -> Vec<LiteratureCaseRow> {
    vec![
        LiteratureCaseRow {
            label: "Hirschberg North Sea".to_owned(),
            reference: "Hirschberg et al. (1984) SPE 11202".to_owned(),
            reservoir_pressure: 450.0 * BARA,
            reservoir_temperature: 373.15,
            bubble_point: 175.0 * BARA,
            measured_onset: 360.0 * BARA,
            in_situ_density: 730.0,
            sara_saturates: 0.58,
            sara_aromatics: 0.26,
            sara_resins: 0.13,
            sara_asphaltenes: 0.03,
            api_gravity: 37.5,
            oil_description: "Light undersaturated North Sea crude".to_owned(),
            field_observation: "MODERATE_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "de Boer Oil A (Severe)".to_owned(),
            reference: "de Boer et al. (1995) SPE 24987".to_owned(),
            reservoir_pressure: 690.0 * BARA,
            reservoir_temperature: 388.15,
            bubble_point: 170.0 * BARA,
            measured_onset: 580.0 * BARA,
            in_situ_density: 710.0,
            sara_saturates: 0.66,
            sara_aromatics: 0.20,
            sara_resins: 0.10,
            sara_asphaltenes: 0.04,
            api_gravity: 41.0,
            oil_description: "Very light crude with high undersaturation".to_owned(),
            field_observation: "SEVERE_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "Burke Prinos (Greece)".to_owned(),
            reference: "Burke et al. (1990) SPE 18273".to_owned(),
            reservoir_pressure: 197.0 * BARA,
            reservoir_temperature: 395.15,
            bubble_point: 105.0 * BARA,
            measured_onset: 165.0 * BARA,
            in_situ_density: 825.0,
            sara_saturates: 0.42,
            sara_aromatics: 0.30,
            sara_resins: 0.18,
            sara_asphaltenes: 0.10,
            api_gravity: 35.0,
            oil_description: "Medium crude with moderate asphaltene content".to_owned(),
            field_observation: "MODERATE_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "Jamaluddin Middle East".to_owned(),
            reference: "Jamaluddin et al. (2002) SPE 74393".to_owned(),
            reservoir_pressure: 345.0 * BARA,
            reservoir_temperature: 394.15,
            bubble_point: 207.0 * BARA,
            measured_onset: 310.0 * BARA,
            in_situ_density: 770.0,
            sara_saturates: 0.55,
            sara_aromatics: 0.24,
            sara_resins: 0.14,
            sara_asphaltenes: 0.07,
            api_gravity: 32.0,
            oil_description: "Medium sour crude with notable asphaltene".to_owned(),
            field_observation: "HIGH_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "Hammami Live Oil".to_owned(),
            reference: "Hammami et al. (2000) SPE 58786".to_owned(),
            reservoir_pressure: 400.0 * BARA,
            reservoir_temperature: 373.15,
            bubble_point: 180.0 * BARA,
            measured_onset: 347.0 * BARA,
            in_situ_density: 745.0,
            sara_saturates: 0.52,
            sara_aromatics: 0.28,
            sara_resins: 0.15,
            sara_asphaltenes: 0.05,
            api_gravity: 36.0,
            oil_description: "Light oil with moderate asphaltene content".to_owned(),
            field_observation: "MODERATE_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "Hassi-Messaoud (Algeria)".to_owned(),
            reference: "Kabour et al. (2014), Hassi-Messaoud field data".to_owned(),
            reservoir_pressure: 480.0 * BARA,
            reservoir_temperature: 391.15,
            bubble_point: 140.0 * BARA,
            measured_onset: 430.0 * BARA,
            in_situ_density: 695.0,
            sara_saturates: 0.67,
            sara_aromatics: 0.19,
            sara_resins: 0.12,
            sara_asphaltenes: 0.02,
            api_gravity: 44.0,
            oil_description: "Very light condensate-like oil, severe asphaltene".to_owned(),
            field_observation: "SEVERE_RISK".to_owned(),
        },
        LiteratureCaseRow {
            label: "Akbarzadeh Heavy Oil".to_owned(),
            reference: "Akbarzadeh et al. (2005) SPE 95514".to_owned(),
            reservoir_pressure: 200.0 * BARA,
            reservoir_temperature: 353.15,
            bubble_point: 90.0 * BARA,
            measured_onset: 155.0 * BARA,
            in_situ_density: 870.0,
            sara_saturates: 0.32,
            sara_aromatics: 0.33,
            sara_resins: 0.22,
            sara_asphaltenes: 0.13,
            api_gravity: 22.0,
            oil_description: "Heavy oil with high asphaltene but good peptization".to_owned(),
            field_observation: "LOW_RISK".to_owned(),
        },
    ]
}

/// The four screening arms, their agreement, error statistics and the literature table.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one, if the
///   SARA group is partially set, or if a positive state is not. A failed arm is an absent
///   row, not an error, as the class's catch is.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_multi_method_benchmark(
    components: &[String],
    z: &[f64],
    eos: &str,
    reservoir_temperature: ThermodynamicTemperature,
    reservoir_pressure: Pressure,
    pressure: Pressure,
    in_situ_density: Option<MassDensity>,
    sara_saturates: Option<f64>,
    sara_aromatics: Option<f64>,
    sara_resins: Option<f64>,
    sara_asphaltenes: Option<f64>,
    measured_onset_pressure: Option<Pressure>,
    measured_ri: Option<f64>,
    measured_ri_onset: Option<f64>,
    api_gravity: Option<f64>,
) -> Result<AsphalteneBenchmarkResult> {
    let spec = &model_gen::ASPHALTENE_MULTI_METHOD_BENCHMARK_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "reservoir_temperature" => Some(reservoir_temperature.value),
            "reservoir_pressure" => Some(reservoir_pressure.value),
            "pressure" => Some(pressure.value),
            "in_situ_density" => in_situ_density.map(|value| value.value),
            "measured_onset_pressure" => measured_onset_pressure.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let n = components.len();
    if z.len() != n {
        return Err(AzothError::invalid_input(
            "z",
            format!("a feed for {n} components has {} entries", z.len()),
        ));
    }
    if let Some(bad) = z.iter().position(|&value| value < 0.0) {
        return Err(AzothError::invalid_input(
            "z",
            format!("z[{bad}] is {} but a mole fraction cannot be negative", z[bad]),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!("the mole fractions sum to {sum}, not to one. They are checked, not renormalised"),
        ));
    }

    let sara = [sara_saturates, sara_aromatics, sara_resins, sara_asphaltenes];
    let provided = sara.iter().filter(|value| value.is_some()).count();
    if provided != 0 && provided != 4 {
        return Err(AzothError::invalid_input(
            "sara_saturates",
            "the four SARA fractions are set together or not at all".to_owned(),
        ));
    }
    let sara_set = provided == 4;

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let cubic = match eos {
        "pr" => crate::Cubic::Pr,
        "srk" => crate::Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("`{other}` is not a cubic the benchmark runs; expected `pr` or `srk`"),
            ));
        }
    };
    let (mixture, _) = databank::mixture_of(&names, cubic, None)?;
    let t = reservoir_temperature.value;
    let reservoir = reservoir_pressure.value;

    let bubble = bubble_pressure(&mixture, reservoir_temperature, z)
        .ok()
        .map(|result| result.pressure.value);

    let mut rows: Vec<BenchmarkMethodRow> = Vec::new();

    // De Boer
    if let Some(density) = in_situ_density {
        if let Some(bubble) = bubble {
            let screening = de_boer_asphaltene_screening(
                reservoir_pressure,
                pascals(bubble),
                density,
                sara[3],
            )?;
            rows.push(BenchmarkMethodRow {
                method: BenchmarkMethod::DeBoer,
                risk: de_boer_name(screening.risk).to_owned(),
                onset_pressure: None,
                bubble_point_pressure: Some(bubble),
                absolute_error: None,
                relative_error: None,
            });
        }
    }

    // SARA
    if let (Some(saturates), Some(asphaltenes)) = (sara[0], sara[3]) {
        let cii = crate::asphaltene_stability::colloidal_instability_index(
            saturates,
            sara[1].expect("all four are set"),
            sara[2].expect("all four are set"),
            asphaltenes,
        );
        rows.push(BenchmarkMethodRow {
            method: BenchmarkMethod::SaraCii,
            risk: sara_band(cii).to_owned(),
            onset_pressure: None,
            bubble_point_pressure: None,
            absolute_error: None,
            relative_error: None,
        });
    }

    // Refractive index
    let oil_ri = measured_ri.or_else(|| {
        in_situ_density.map(|density| {
            refractive_index_from_density(density)
                .map(|result| result.refractive_index)
        })
        .and_then(std::result::Result::ok)
    });
    let onset_ri = measured_ri_onset.or_else(|| {
        sara_set.then(|| {
            refractive_index_onset_from_sara(
                sara[0].expect("all four are set"),
                sara[1].expect("all four are set"),
                sara[2].expect("all four are set"),
                sara[3].expect("all four are set"),
            )
            .map(|result| result.onset_refractive_index)
        })
        .and_then(std::result::Result::ok)
    });
    if let (Some(oil), Some(onset)) = (oil_ri, onset_ri) {
        if let Ok(stability) = refractive_index_stability(Some(oil), Some(onset), None) {
            rows.push(BenchmarkMethodRow {
                method: BenchmarkMethod::RefractiveIndex,
                risk: ri_name(stability.stability).to_owned(),
                onset_pressure: None,
                bubble_point_pressure: None,
                absolute_error: None,
                relative_error: None,
            });
        }
    }

    // Flory-Huggins
    let mut fh_config = Config {
        asphalt_molar_volume_cm3: 682.0,
        delta_asphaltene: 21.0,
        delta_temperature_coefficient: 0.0,
        delta_reference_temperature: 298.15,
        asphaltene_molar_mass: 750.0,
        asphaltene_density: 1100.0,
        asphaltene_mass_fraction: 0.05,
        delta_rho_a: 17.347e-3,
        delta_rho_b: 2.904,
        use_eos: false,
        live_oil_basis: true,
        fractions: 1,
        shape: 2.5,
    };
    if let Some(api) = api_gravity {
        fh_config = configure_from_api(fh_config, api);
    }
    if sara_set {
        fh_config = configure_from_sara(
            fh_config,
            sara[0].expect("all four are set"),
            sara[1].expect("all four are set"),
            sara[2].expect("all four are set"),
            sara[3].expect("all four are set"),
        );
    }
    if let Some(asphaltenes) = sara[3] {
        fh_config.asphaltene_mass_fraction = asphaltenes;
    }
    fh_config = calibrate(
        fh_config,
        &mixture,
        t,
        pressure.value,
        z,
    )?;
    let onsets = onset_pressures(
        &mixture,
        t,
        pressure.value,
        FH_CURVE_MINIMUM_BAR * BARA,
        z,
        &fh_config,
        FH_STEP_BAR,
        FH_ONSET_THRESHOLD,
        FH_TOLERANCE_BAR,
    );
    let fh_onset = onsets.upper;
    let fh_risk = match fh_onset {
        Some(onset) if reservoir > onset + 50.0 * BARA => "STABLE",
        Some(onset) if reservoir > onset => "MODERATE_RISK",
        Some(_) => "HIGH_RISK",
        None => "STABLE",
    };
    rows.push(BenchmarkMethodRow {
        method: BenchmarkMethod::FloryHuggins,
        risk: fh_risk.to_owned(),
        onset_pressure: fh_onset,
        bubble_point_pressure: None,
        absolute_error: None,
        relative_error: None,
    });

    // The precipitation curve, `generatePrecipitationCurve`.
    let mut curves = Vec::new();
    let step = if FH_CURVE_POINTS > 1 {
        (reservoir - FH_CURVE_MINIMUM_BAR * BARA) / (FH_CURVE_POINTS as f64 - 1.0)
    } else {
        0.0
    };
    for index in 0..FH_CURVE_POINTS {
        let p = reservoir - index as f64 * step;
        let fraction = crate::flory_huggins::precipitated_at(&mixture, t, p, z, &fh_config)
            .unwrap_or(0.0);
        curves.push(BenchmarkCurveRow {
            method: BenchmarkMethod::FloryHuggins,
            pressure: p,
            precipitated_wt_percent: fraction * 100.0,
        });
    }

    // The errors against the measured onset.
    if let Some(measured) = measured_onset_pressure {
        for row in &mut rows {
            if let Some(onset) = row.onset_pressure {
                let error = (onset - measured.value).abs();
                row.absolute_error = Some(error);
                row.relative_error = Some(error / measured.value * 100.0);
            }
        }
    }

    // Agreement and the counts.
    let methods: Vec<BenchmarkMethod> = rows.iter().map(|row| row.method).collect();
    let mut agreement = Vec::new();
    for (i, first) in rows.iter().enumerate() {
        for (j, second) in rows.iter().enumerate() {
            agreement.push(BenchmarkAgreementRow {
                method_a: methods[i],
                method_b: methods[j],
                agrees: i == j || risks_agree(&first.risk, &second.risk),
            });
        }
    }
    let mut stable_count = 0.0;
    let mut moderate_count = 0.0;
    let mut high_count = 0.0;
    for row in &rows {
        // The class's own count treats any name containing `STABLE` as stable - which
        // makes `HIGHLY_UNSTABLE` a stable count as well, its JSON's long-standing quirk.
        if row.risk.contains("STABLE") || row.risk == "NO_PROBLEM" || row.risk == "VERY_STABLE" {
            stable_count += 1.0;
        } else if row.risk.contains("HIGH")
            || row.risk.contains("SEVERE")
            || row.risk.contains("UNSTABLE")
        {
            high_count += 1.0;
        } else {
            moderate_count += 1.0;
        }
    }
    let total = stable_count + moderate_count + high_count;
    let consensus = if total > 0.0 {
        if stable_count >= total * 0.6 {
            Some(BenchmarkConsensus::Stable)
        } else if high_count >= total * 0.6 {
            Some(BenchmarkConsensus::HighRisk)
        } else {
            Some(BenchmarkConsensus::Inconclusive)
        }
    } else {
        None
    };

    let (
        methods_with_onset,
        aad,
        aard,
        rmsd,
        max_error,
        best_method,
        best_method_error,
        worst_method,
        worst_method_error,
    ) = if let Some(measured) = measured_onset_pressure {
        let mut sum_abs = 0.0;
        let mut sum_rel = 0.0;
        let mut sum_sq = 0.0;
        let mut max = 0.0f64;
        let mut best: Option<(BenchmarkMethod, f64)> = None;
        let mut worst: Option<(BenchmarkMethod, f64)> = None;
        let mut count = 0usize;
        for row in &rows {
            let (Some(error), Some(relative)) = (row.absolute_error, row.relative_error) else {
                continue;
            };
            sum_abs += error;
            sum_rel += relative;
            sum_sq += error * error;
            count += 1;
            max = max.max(error);
            if best.is_none_or(|(_, value)| error < value) {
                best = Some((row.method, error));
            }
            if worst.is_none_or(|(_, value)| error > value) {
                worst = Some((row.method, error));
            }
        }
        if count == 0 {
            (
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
        } else {
            let n = count as f64;
            let _ = measured;
            (
                Some(count as f64),
                Some(sum_abs / n),
                Some(sum_rel / n),
                Some((sum_sq / n).sqrt()),
                Some(max),
                best.map(|(method, _)| method),
                best.map(|(_, value)| value),
                worst.map(|(method, _)| method),
                worst.map(|(_, value)| value),
            )
        }
    } else {
        (
            None, None, None, None, None, None, None, None, None,
        )
    };

    Ok(AsphalteneBenchmarkResult {
        methods: rows,
        agreement,
        curves,
        stable_count,
        moderate_count,
        high_risk_count: high_count,
        consensus,
        methods_with_onset,
        aad,
        aard,
        rmsd,
        max_error,
        best_method,
        best_method_error,
        worst_method,
        worst_method_error,
        literature_cases: literature_cases(),
        warnings,
    })
}
