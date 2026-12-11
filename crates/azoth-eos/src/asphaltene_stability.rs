//! `eos.asphaltene_stability` - the stability analyzer's screening and its onset evidence.
//!
//! NeqSim's `AsphalteneStabilityAnalyzer`: the SARA colloidal instability index and its
//! bands, the De Boer delegation, the solid onset pressure and temperature, the bubble
//! point, and the precipitation envelope the three build. Spec:
//! `specs/models/eos/asphaltene_stability.toml`. Oracle:
//! `validation/neqsim/captures/asphaltene_remainder_probe.tsv`.
//!
//! **The analyzer's methods throw and its callers catch.** `calculateOnsetPressure`,
//! `calculateOnsetTemperature` and `calculateBubblePointPressure` raise on a state they
//! cannot answer, and the class's own envelope catches the first and sets NaN. This id
//! reports an absent value for each such row rather than removing the others: one failing
//! piece of evidence is not a failed analysis.

use azoth_core::units::{MassDensity, Pressure, ThermodynamicTemperature, kelvins, pascals};
use azoth_core::{AzothError, Result, apply_checks};

use crate::asphaltene_onset_pressure::asphaltene_onset_pressure;
use crate::asphaltene_onset_temperature::asphaltene_onset_temperature;
use crate::bubble_pressure::bubble_pressure;
use crate::databank;
use crate::de_boer_asphaltene_screening::de_boer_asphaltene_screening;
use crate::model_gen;
use crate::results::{
    AsphalteneEnvelopeRow, AsphalteneRisk, AsphalteneStabilityResult, DeBoerRisk,
};

/// The class's `CII_STABLE_LIMIT`.
const CII_STABLE_LIMIT: f64 = 0.7;

/// The class's `CII_UNSTABLE_LIMIT`.
const CII_UNSTABLE_LIMIT: f64 = 0.9;

/// The class's severe band's own limit.
const CII_SEVERE_LIMIT: f64 = 1.1;

/// NeqSim's pressure unit, for the class's bara-valued defaults.
const BARA: f64 = 1.0e5;

/// The class's default pressure-flash minimum, bara.
const DEFAULT_MINIMUM_PRESSURE: f64 = 1.0;

/// The class's default pressure step, bara.
const DEFAULT_STEP: f64 = 5.0;

/// The class's default pressure tolerance, bara.
const DEFAULT_TOLERANCE: f64 = 0.1;

/// The class's Colloidal Instability Index, `(S + A) / (Ar + R)`.
pub(crate) fn colloidal_instability_index(
    saturates: f64,
    aromatics: f64,
    resins: f64,
    asphaltenes: f64,
) -> f64 {
    let denominator = aromatics + resins;
    if denominator < 1.0e-10 {
        f64::INFINITY
    } else {
        (saturates + asphaltenes) / denominator
    }
}

/// The class's resin-to-asphaltene ratio, `R / A`.
pub(crate) fn resin_to_asphaltene_ratio(resins: f64, asphaltenes: f64) -> f64 {
    if asphaltenes < 1.0e-10 {
        f64::INFINITY
    } else {
        resins / asphaltenes
    }
}

/// The class's `evaluateSARAStability`: the CII bands, MODERATE for a non-finite index.
pub(crate) fn sara_risk(cii: f64) -> AsphalteneRisk {
    if !cii.is_finite() {
        return AsphalteneRisk::ModerateRisk;
    }
    if cii < CII_STABLE_LIMIT {
        AsphalteneRisk::Stable
    } else if cii < CII_UNSTABLE_LIMIT {
        AsphalteneRisk::ModerateRisk
    } else if cii < CII_SEVERE_LIMIT {
        AsphalteneRisk::HighRisk
    } else {
        AsphalteneRisk::SevereRisk
    }
}

/// The class's `deBoerScreening`: below saturation is a dissolution risk, else the De Boer
/// bands mapped onto the analyzer's five.
fn de_boer_risk(
    reservoir: f64,
    saturation: f64,
    density: f64,
) -> Result<(AsphalteneRisk, Option<f64>)> {
    if reservoir - saturation < 0.0 {
        // Below saturation is a dissolution risk, not a deposition screen: the analyzer
        // answers it before it builds a De Boer screening, so no index exists.
        return Ok((AsphalteneRisk::LowRisk, None));
    }
    let screening = de_boer_asphaltene_screening(
        pascals(reservoir),
        pascals(saturation),
        azoth_core::units::kilograms_per_cubic_meter(density),
        None,
    )?;
    let risk = match screening.risk {
        DeBoerRisk::NoProblem => AsphalteneRisk::Stable,
        DeBoerRisk::SlightProblem => AsphalteneRisk::LowRisk,
        DeBoerRisk::ModerateProblem => AsphalteneRisk::ModerateRisk,
        DeBoerRisk::SevereProblem => AsphalteneRisk::HighRisk,
    };
    Ok((risk, Some(screening.risk_index)))
}

/// The stability analyzer's answer.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is the wrong length or does not sum to one, if an
///   SARA group is partially set, or if the envelope's range is not a positive interval.
/// * [`AzothError::OutOfRange`] if a positive state or envelope temperature is not.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn asphaltene_stability(
    components: &[String],
    z: &[f64],
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
    eos: &str,
    sara_saturates: Option<f64>,
    sara_aromatics: Option<f64>,
    sara_resins: Option<f64>,
    sara_asphaltenes: Option<f64>,
    reservoir_pressure: Option<Pressure>,
    saturation_pressure: Option<Pressure>,
    in_situ_density: Option<MassDensity>,
    envelope_min_temperature: Option<ThermodynamicTemperature>,
    envelope_max_temperature: Option<ThermodynamicTemperature>,
    envelope_points: Option<f64>,
) -> Result<AsphalteneStabilityResult> {
    let spec = &model_gen::ASPHALTENE_STABILITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "temperature" => Some(temperature.value),
            "pressure" => Some(pressure.value),
            "reservoir_pressure" => reservoir_pressure.map(|value| value.value),
            "saturation_pressure" => saturation_pressure.map(|value| value.value),
            "in_situ_density" => in_situ_density.map(|value| value.value),
            "envelope_min_temperature" => envelope_min_temperature.map(|value| value.value),
            "envelope_max_temperature" => envelope_max_temperature.map(|value| value.value),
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
    let (cii, ratio, risk) = if provided == 4 {
        let saturates = sara[0].expect("all four are set");
        let aromatics = sara[1].expect("all four are set");
        let resins = sara[2].expect("all four are set");
        let asphaltenes = sara[3].expect("all four are set");
        let cii = colloidal_instability_index(saturates, aromatics, resins, asphaltenes);
        (
            cii.is_finite().then_some(cii),
            {
                let value = resin_to_asphaltene_ratio(resins, asphaltenes);
                value.is_finite().then_some(value)
            },
            sara_risk(cii),
        )
    } else {
        (None, None, AsphalteneRisk::ModerateRisk)
    };

    let de_boer = match (reservoir_pressure, saturation_pressure, in_situ_density) {
        (Some(reservoir), Some(saturation), Some(density)) => {
            let (risk, index) = de_boer_risk(reservoir.value, saturation.value, density.value)?;
            Some((risk, index))
        }
        _ => None,
    };

    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let cubic = match eos {
        "pr" => crate::Cubic::Pr,
        "srk" => crate::Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!("`{other}` is not a cubic the analyzer runs; expected `pr` or `srk`"),
            ));
        }
    };
    let (mixture, _) = databank::mixture_of(&names, cubic, None)?;

    let bubble = bubble_pressure(&mixture, temperature, z)
        .ok()
        .map(|result| result.pressure.value);

    let onset = asphaltene_onset_pressure(
        components,
        z,
        temperature,
        pressure,
        eos,
        Some(pascals(DEFAULT_MINIMUM_PRESSURE * BARA)),
        Some(pascals(DEFAULT_STEP * BARA)),
        Some(pascals(DEFAULT_TOLERANCE * BARA)),
        Some(true),
        None,
    )
    .ok();

    let onset_temperature = asphaltene_onset_temperature(
        components,
        z,
        pressure,
        temperature,
        eos,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .ok()
    .and_then(|result| result.onset_temperature);

    let envelope = match (
        envelope_min_temperature,
        envelope_max_temperature,
        envelope_points,
    ) {
        (Some(minimum), Some(maximum), Some(points)) => {
            let rows = envelope_rows(
                components,
                z,
                pressure,
                eos,
                &mixture,
                minimum.value,
                maximum.value,
                points,
            )?;
            Some(rows)
        }
        (None, None, None) => None,
        _ => {
            return Err(AzothError::invalid_input(
                "envelope_points",
                "the envelope's range is set together or not at all".to_owned(),
            ));
        }
    };

    Ok(AsphalteneStabilityResult {
        cii,
        resin_ratio: ratio,
        sara_risk: risk,
        de_boer_risk: de_boer.map(|(risk, _)| risk),
        de_boer_index: de_boer.and_then(|(_, index)| index),
        onset_pressure: onset.as_ref().and_then(|result| result.onset_pressure),
        lower_onset_pressure: onset
            .as_ref()
            .and_then(|result| result.lower_onset_pressure),
        onset_temperature,
        bubble_point_pressure: bubble,
        envelope: envelope.unwrap_or_default(),
        warnings,
    })
}

/// The class's `generatePrecipitationEnvelope`: one row per temperature from the minimum
/// to the maximum, with the onset the system's own pressure starts and the bubble point.
#[allow(clippy::too_many_arguments)]
fn envelope_rows(
    components: &[String],
    z: &[f64],
    pressure: Pressure,
    eos: &str,
    mixture: &crate::mixture::Mixture,
    minimum: f64,
    maximum: f64,
    points: f64,
) -> Result<Vec<AsphalteneEnvelopeRow>> {
    if !points.is_finite() || points < 1.0 || (points - points.round()).abs() > 1.0e-09 {
        return Err(AzothError::invalid_input(
            "envelope_points",
            "the envelope needs a whole number of points, at least one".to_owned(),
        ));
    }
    if !maximum.is_finite() || maximum < minimum || minimum <= 0.0 {
        return Err(AzothError::invalid_input(
            "envelope_min_temperature",
            format!("the range [{minimum}, {maximum}] K is not a positive interval"),
        ));
    }
    let count = points as usize;
    let step = if count > 1 {
        (maximum - minimum) / (count as f64 - 1.0)
    } else {
        0.0
    };
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let t = minimum + index as f64 * step;
        let onset = asphaltene_onset_pressure(
            components,
            z,
            kelvins(t),
            pressure,
            eos,
            Some(pascals(DEFAULT_MINIMUM_PRESSURE * BARA)),
            Some(pascals(DEFAULT_STEP * BARA)),
            Some(pascals(DEFAULT_TOLERANCE * BARA)),
            Some(true),
            None,
        )
        .ok();
        let bubble = bubble_pressure(mixture, kelvins(t), z)
            .ok()
            .map(|result| result.pressure.value);
        rows.push(AsphalteneEnvelopeRow {
            temperature: t,
            upper_onset: onset.as_ref().and_then(|result| result.onset_pressure),
            lower_onset: onset
                .as_ref()
                .and_then(|result| result.lower_onset_pressure),
            bubble_point: bubble,
        });
    }
    Ok(rows)
}
