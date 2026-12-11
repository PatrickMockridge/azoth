//! `eos.asphaltene_method_comparison` - De Boer against the thermodynamic screening.
//!
//! NeqSim's `AsphalteneMethodComparison`: it computes the bubble point and the in-situ oil
//! density, screens them with the De Boer plot, reads the SARA index and the analyzer's
//! risk, and searches the asphaltene onset from the reservoir pressure. Spec:
//! `specs/models/eos/asphaltene_method_comparison.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! **The class's report is presentation.** Its verdict is three problem flags - De Boer
//! not NO_PROBLEM, the analyzer not STABLE, the SARA index at or above 0.7 - and its
//! confidence is HIGH when all three agree and MODERATE when they do not.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::asphaltene_onset_pressure::asphaltene_onset_pressure;
use crate::asphaltene_stability::{
    colloidal_instability_index, resin_to_asphaltene_ratio, sara_risk,
};
use crate::databank;
use crate::de_boer_asphaltene_screening::de_boer_asphaltene_screening;
use crate::flory_huggins::oil_state;
use crate::flory_huggins_asphaltene::config;
use crate::model_gen;
use crate::results::AsphalteneRisk;
use crate::results::{
    AsphalteneComparisonConfidence, AsphalteneComparisonVerdict, AsphalteneMethodComparisonResult,
    AsphalteneOnsetStatus, DeBoerRisk,
};

/// The class's own default configuration for the density flash's oil state; only its
/// density is read here, and every field below is the Flory-Huggins model's default.
#[allow(clippy::too_many_arguments)]
fn density_config() -> Result<crate::flory_huggins::Config> {
    config(
        azoth_core::units::cubic_meters_per_mole(682.0e-6),
        21.0,
        azoth_core::units::kilograms_per_mole(0.750),
        azoth_core::units::kilograms_per_cubic_meter(1100.0),
        0.05,
        17.347e-3,
        2.904,
        kelvins(298.15),
        0.0,
        "density_correlation",
        true,
        1.0,
        2.5,
    )
}

/// The in-situ oil density at a state, as the class's physical-properties read gives it.
fn in_situ_density(
    mixture: &crate::mixture::Mixture,
    temperature: f64,
    pressure: f64,
    z: &[f64],
) -> Result<f64> {
    let state = oil_state(mixture, temperature, pressure, z, &density_config()?)?;
    Ok(state.density)
}

/// De Boer, SARA and the thermodynamic onset side by side.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one, if the
///   SARA group is partially set, or if `eos` is not a cubic. The class's own failed
///   sub-calculations are absent rows, not errors.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_method_comparison(
    components: &[String],
    z: &[f64],
    eos: &str,
    reservoir_temperature: ThermodynamicTemperature,
    reservoir_pressure: Pressure,
    sara_saturates: Option<f64>,
    sara_aromatics: Option<f64>,
    sara_resins: Option<f64>,
    sara_asphaltenes: Option<f64>,
) -> Result<AsphalteneMethodComparisonResult> {
    let spec = &model_gen::ASPHALTENE_METHOD_COMPARISON_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "reservoir_temperature" => Some(reservoir_temperature.value),
            "reservoir_pressure" => Some(reservoir_pressure.value),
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
            format!(
                "z[{bad}] is {} but a mole fraction cannot be negative",
                z[bad]
            ),
        ));
    }
    let sum: f64 = z.iter().sum();
    if (sum - 1.0).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "the mole fractions sum to {sum}, not to one. They are checked, not renormalised"
            ),
        ));
    }

    let sara = [
        sara_saturates,
        sara_aromatics,
        sara_resins,
        sara_asphaltenes,
    ];
    let provided = sara.iter().filter(|value| value.is_some()).count();
    if provided != 0 && provided != 4 {
        return Err(AzothError::invalid_input(
            "sara_saturates",
            "the four SARA fractions are set together or not at all".to_owned(),
        ));
    }
    let sara_values = provided == 4;
    let (cii, cii_raw, ratio, risk) = if sara_values {
        let saturates = sara[0].expect("all four are set");
        let aromatics = sara[1].expect("all four are set");
        let resins = sara[2].expect("all four are set");
        let asphaltenes = sara[3].expect("all four are set");
        let cii = colloidal_instability_index(saturates, aromatics, resins, asphaltenes);
        let ratio = resin_to_asphaltene_ratio(resins, asphaltenes);
        (
            cii.is_finite().then_some(cii),
            Some(cii),
            ratio.is_finite().then_some(ratio),
            sara_risk(cii),
        )
    } else {
        (None, None, None, AsphalteneRisk::ModerateRisk)
    };

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let cubic = match eos {
        "pr" => crate::Cubic::Pr,
        "srk" => crate::Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("`{other}` is not a cubic the comparison runs; expected `pr` or `srk`"),
            ));
        }
    };
    let (mixture, _) = databank::mixture_of(&names, cubic, None)?;

    let bubble = crate::bubble_pressure::bubble_pressure(&mixture, reservoir_temperature, z)
        .ok()
        .map(|result| result.pressure.value);
    let density = in_situ_density(
        &mixture,
        reservoir_temperature.value,
        reservoir_pressure.value,
        z,
    )
    .ok();

    let screening = match (bubble, density) {
        (Some(bubble), Some(density)) => de_boer_asphaltene_screening(
            reservoir_pressure,
            pascals(bubble),
            azoth_core::units::kilograms_per_cubic_meter(density),
            sara[3],
        )
        .ok(),
        _ => None,
    };

    let onset = asphaltene_onset_pressure(
        components,
        z,
        reservoir_temperature,
        reservoir_pressure,
        eos,
        Some(pascals(1.0e5)),
        Some(pascals(5.0e5)),
        Some(pascals(1.0e4)),
        Some(true),
        None,
    );
    let (onset_pressure, onset_status) = match onset {
        Ok(result) => match result.onset_pressure {
            Some(value) => (Some(value), AsphalteneOnsetStatus::Converged),
            None => (None, AsphalteneOnsetStatus::NotFound),
        },
        Err(_) => (None, AsphalteneOnsetStatus::Unavailable),
    };

    let de_boer = screening.as_ref().map(|screening| {
        let risk = match screening.risk {
            DeBoerRisk::NoProblem => AsphalteneRisk::Stable,
            DeBoerRisk::SlightProblem => AsphalteneRisk::LowRisk,
            DeBoerRisk::ModerateProblem => AsphalteneRisk::ModerateRisk,
            DeBoerRisk::SevereProblem => AsphalteneRisk::HighRisk,
        };
        (risk, screening)
    });
    let de_boer_band = de_boer.map(|(risk, _)| risk);
    let de_boer_problem = de_boer_band.is_some_and(|risk| risk != AsphalteneRisk::Stable);
    let cpa_problem = risk != AsphalteneRisk::Stable;
    // The class's SARA flag is `cii >= 0.7` on the raw index, so an infinite index (a
    // zero aromatics-plus-resins denominator) is a problem.
    let sara_problem = cii_raw.is_some_and(|value| !value.is_nan() && value >= 0.7);
    let problem_count =
        usize::from(de_boer_problem) + usize::from(cpa_problem) + usize::from(sara_problem);
    let verdict = match problem_count {
        0 => AsphalteneComparisonVerdict::AllLowRisk,
        3 => AsphalteneComparisonVerdict::AllHighRisk,
        _ => AsphalteneComparisonVerdict::Disagree,
    };
    let confidence = if problem_count == 0 || problem_count == 3 {
        AsphalteneComparisonConfidence::High
    } else {
        AsphalteneComparisonConfidence::Moderate
    };

    Ok(AsphalteneMethodComparisonResult {
        bubble_point_pressure: bubble,
        in_situ_density: density,
        api_gravity: screening
            .as_ref()
            .and_then(|screening| screening.api_gravity),
        de_boer_risk: de_boer_band,
        de_boer_index: screening.as_ref().map(|screening| screening.risk_index),
        cii,
        resin_ratio: ratio,
        sara_risk: risk,
        onset_pressure,
        onset_status,
        verdict,
        confidence,
        warnings,
    })
}
