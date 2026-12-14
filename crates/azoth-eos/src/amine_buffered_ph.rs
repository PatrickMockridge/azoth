//! `eos.amine_buffered_ph` - NeqSim's `AmineBufferedPH` temperature correction.
//!
//! Spec: `specs/models/eos/amine_buffered_ph.toml`. A direct model: the pKa
//! correlations, the water neutral-pH correlation, the Henderson-Hasselbalch
//! free-base fraction and the temperature correction are closed-form scalar maps.

use azoth_core::units::ThermodynamicTemperature;
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};

use crate::model_gen;
use crate::results::{AlkalineMarginVerdict, AmineBufferedPhResult};

/// `BufferAmine.DEA` and `BufferAmine.MDEA`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AmineKind {
    Dea,
    Mdea,
}

/// Parse an amine name, with the class field's DEA default.
pub(crate) fn parse_amine(amine: Option<&str>) -> Result<AmineKind> {
    match amine {
        None | Some("dea") => Ok(AmineKind::Dea),
        Some("mdea") => Ok(AmineKind::Mdea),
        Some(other) => Err(AzothError::invalid_input(
            "amine",
            format!("{other} is not one of dea or mdea"),
        )),
    }
}

/// `BufferAmine.getPKa`: `pKa = -(k1 + k2/T + k3 ln T + k4 T)/ln(10) - basisOffset`.
pub(crate) fn pka(amine: AmineKind, temperature_k: f64) -> f64 {
    let (k1, k2, k3, k4, offset) = match amine {
        AmineKind::Dea => (-13.34, -4218.7, 0.0, 0.009872, 1.7444),
        AmineKind::Mdea => (-50.77, -4044.8, 7.848, 0.0, 0.0),
    };
    let ln_k = k1 + k2 / temperature_k + k3 * temperature_k.ln() + k4 * temperature_k;
    -ln_k / std::f64::consts::LN_10 - offset
}

/// `AmineBufferedPH.neutralPH`: `(4470.99/T - 6.0875 + 0.01706 T)/2`, with T in kelvin.
pub(crate) fn neutral_ph(temperature_k: f64) -> f64 {
    (4470.99 / temperature_k - 6.0875 + 0.01706 * temperature_k) / 2.0
}

/// `AmineBufferedPH.freeBaseFraction`: `1 / (1 + 10^(pKa - pH))`.
pub(crate) fn free_base_fraction(ph: f64, pka: f64) -> f64 {
    1.0 / (1.0 + 10.0_f64.powf(pka - ph))
}

/// `AmineBufferedPH.classify`: the band of an alkaline margin.
pub(crate) fn classify(margin: f64) -> AlkalineMarginVerdict {
    if margin >= 2.0 {
        AlkalineMarginVerdict::Robust
    } else if margin >= 1.5 {
        AlkalineMarginVerdict::Adequate
    } else if margin >= 1.0 {
        AlkalineMarginVerdict::Marginal
    } else {
        AlkalineMarginVerdict::Insufficient
    }
}

/// The closed-form state `calculate()` builds, with no checks or warnings.
pub(crate) struct BufferedState {
    pub(crate) pka_at_measurement: f64,
    pub(crate) pka_at_operating: f64,
    pub(crate) ph_shift: f64,
    pub(crate) operating_ph: f64,
    pub(crate) neutral_ph_at_measurement: f64,
    pub(crate) neutral_ph_at_operating: f64,
    pub(crate) margin_at_measurement: f64,
    pub(crate) margin_at_operating: f64,
}

/// The pure `calculate()` arithmetic; callers have already validated their inputs.
pub(crate) fn buffered_state(
    amine: AmineKind,
    measured_ph: f64,
    measurement_temperature_k: f64,
    operating_temperature_k: f64,
) -> BufferedState {
    let pka_at_measurement = pka(amine, measurement_temperature_k);
    let pka_at_operating = pka(amine, operating_temperature_k);
    let ph_shift = pka_at_operating - pka_at_measurement;
    let operating_ph = measured_ph + ph_shift;
    let neutral_ph_at_measurement = neutral_ph(measurement_temperature_k);
    let neutral_ph_at_operating = neutral_ph(operating_temperature_k);
    let margin_at_measurement = measured_ph - neutral_ph_at_measurement;
    let margin_at_operating = operating_ph - neutral_ph_at_operating;
    BufferedState {
        pka_at_measurement,
        pka_at_operating,
        ph_shift,
        operating_ph,
        neutral_ph_at_measurement,
        neutral_ph_at_operating,
        margin_at_measurement,
        margin_at_operating,
    }
}

/// The class's always-present ideal-solution basis note.
pub(crate) fn push_ideal_solution_warning(warnings: &mut Vec<Warning>) {
    warnings.push(Warning::new(
        WarningCode::OutOfValidRange,
        "Ideal-solution buffer shift: activity coefficients are not included, so this is a \
         screening estimate; a rigorous electrolyte flash on the same reaction data gives a \
         smaller shift at high temperature and the true value is bracketed between the two",
    ));
}

/// One amine-buffered fluid's in-situ pH, margins and screening verdict.
///
/// # Errors
/// * [`AzothError::InvalidInput`] for an unknown amine.
/// * [`AzothError::OutOfRange`] from the declared input ranges.
pub fn amine_buffered_ph(
    measured_ph: f64,
    measurement_temperature: ThermodynamicTemperature,
    operating_temperature: ThermodynamicTemperature,
    amine: Option<&str>,
    glycol_mass_fraction: Option<f64>,
) -> Result<AmineBufferedPhResult> {
    let amine = parse_amine(amine)?;
    let spec = &model_gen::AMINE_BUFFERED_PH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "measured_ph" => Some(measured_ph),
            "measurement_temperature" => Some(measurement_temperature.value),
            "operating_temperature" => Some(operating_temperature.value),
            "glycol_mass_fraction" => glycol_mass_fraction,
            _ => None,
        },
        &mut warnings,
    )?;

    let state = buffered_state(
        amine,
        measured_ph,
        measurement_temperature.value,
        operating_temperature.value,
    );
    let verdict = classify(state.margin_at_operating);
    push_ideal_solution_warning(&mut warnings);

    Ok(AmineBufferedPhResult {
        pka_at_measurement: state.pka_at_measurement,
        pka_at_operating: state.pka_at_operating,
        ph_shift: state.ph_shift,
        operating_ph: state.operating_ph,
        neutral_ph_at_measurement: state.neutral_ph_at_measurement,
        neutral_ph_at_operating: state.neutral_ph_at_operating,
        margin_at_measurement: state.margin_at_measurement,
        margin_at_operating: state.margin_at_operating,
        margin_loss: state.margin_at_measurement - state.margin_at_operating,
        verdict,
        warnings,
    })
}
