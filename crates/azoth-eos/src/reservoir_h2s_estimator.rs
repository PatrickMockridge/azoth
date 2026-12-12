//! `eos.reservoir_h2s_estimator` - the buffered H2S of a reservoir fluid.
//!
//! Spec: `specs/models/eos/reservoir_h2s_estimator.toml`. NeqSim's
//! `ReservoirH2SEstimator` buffers H2S with pyrite and an Fe-carbonate, reports the two
//! phase-rule margins, and inverts the buffer in
//! `eos.reservoir_h2s_equilibration_temperature`. The solve itself is `mineral_gas_solve`.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};

use crate::mineral_gas_solve::{BufferedH2s, H2S_SEED, ReservoirFluid, buffered_h2s};
use crate::model_gen;
use crate::results::ReservoirH2sEstimatorResult;

/// The Fe-carbonate activity calibrated to the Haaland et al. (1999) NCS correlation.
pub(crate) const NCS_CALIBRATED_FE_CARBONATE_ACTIVITY: f64 = 0.38;
/// Below this temperature mineral equilibrium is unlikely to control H2S, K.
const KINETIC_LIMIT_TEMPERATURE: f64 = 343.15;
/// Above this temperature thermochemical sulfate reduction can add H2S, K.
const TSR_ONSET_TEMPERATURE: f64 = 393.15;

/// One buffered estimate and its warnings.
pub(crate) struct Estimate {
    /// The solve and the two margins.
    pub(crate) buffered: BufferedH2s,
    /// The class's warning list.
    pub(crate) warnings: Vec<Warning>,
}

/// The composition with H2S appended if the caller omitted it; the solve seeds it.
pub(crate) fn with_h2s<'a>(components: &[&'a str], z: &[f64]) -> Result<(Vec<&'a str>, Vec<f64>)> {
    if z.len() != components.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a feed for {} components has {} entries",
                components.len(),
                z.len()
            ),
        ));
    }
    let mut names: Vec<&'a str> = components.to_vec();
    let mut composition = z.to_vec();
    // A UMR-PRU-MC mixture is undefined with a zero fraction, so H2S is seeded at the
    // class's trace amount rather than appended at zero; the solve starts there.
    match names.iter().position(|candidate| *candidate == "H2S") {
        Some(index) if composition[index] == 0.0 => {
            let scale = 1.0 / (1.0 + H2S_SEED);
            for value in &mut composition {
                *value *= scale;
            }
            composition[index] = H2S_SEED * scale;
        }
        Some(_) => {}
        None => {
            let scale = 1.0 / (1.0 + H2S_SEED);
            for value in &mut composition {
                *value *= scale;
            }
            names.push("H2S");
            composition.push(H2S_SEED * scale);
        }
    }
    Ok((names, composition))
}

/// Checks the fluid the class refuses and buffers its H2S.
pub(crate) fn estimate(
    fluid: &ReservoirFluid,
    fe_carbonate_activity: f64,
    water_activity: f64,
    sulfate_minerals_present: bool,
) -> Result<Estimate> {
    if !fluid.has("methane") || !fluid.has("CO2") {
        return Err(AzothError::invalid_input(
            "components",
            "Fluid must contain methane and CO2",
        ));
    }
    let buffered = buffered_h2s(fluid, fe_carbonate_activity, water_activity)?;
    let mut warnings = buffered.solve.warnings.clone();
    if buffered.siderite_margin < 0.0 {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "CO2 fugacity below the siderite-magnetite boundary: siderite is not stable \
             and the pyrite-siderite buffer does not apply",
        ));
    }
    if buffered.pyrite_margin < 0.0 {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Buffered H2S below the pyrite-pyrrhotite boundary: pyrite is not stable",
        ));
    }
    let temperature = fluid.temperature.value;
    if temperature < KINETIC_LIMIT_TEMPERATURE {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Below about 70 C mineral equilibrium is slow; measured H2S is usually lower \
             (or controlled by bacterial sulfate reduction)",
        ));
    }
    if sulfate_minerals_present && temperature > TSR_ONSET_TEMPERATURE {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Sulfate minerals present above about 120 C: thermochemical sulfate reduction \
             can raise H2S above the buffer until iron is exhausted",
        ));
    }
    Ok(Estimate { buffered, warnings })
}

/// The buffered H2S of a reservoir fluid.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the fluid lacks methane or CO2, a reaction gas, or a
///   component the databank does not carry.
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, or an activity
///   outside `(0, 1]`.
/// * Whatever the flash refuses.
#[allow(non_snake_case, clippy::too_many_arguments)] // `T`, `P` and the spec's list
pub fn reservoir_h2s_estimator(
    components: &[&str],
    eos: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    fe_carbonate_activity: Option<f64>,
    water_activity: Option<f64>,
    sulfate_minerals_present: Option<bool>,
) -> Result<ReservoirH2sEstimatorResult> {
    let spec = &model_gen::RESERVOIR_H2S_ESTIMATOR_SPEC;
    let fe = fe_carbonate_activity.unwrap_or(NCS_CALIBRATED_FE_CARBONATE_ACTIVITY);
    let water = water_activity.unwrap_or(1.0);
    let sulfate = sulfate_minerals_present.unwrap_or(false);
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "fe_carbonate_activity" => Some(fe),
            "water_activity" => Some(water),
            _ => None,
        },
        &mut warnings,
    )?;

    let (names, composition) = with_h2s(components, z)?;
    let fluid = ReservoirFluid::new(&names, eos, T, P, &composition)?;
    let estimate = estimate(&fluid, fe, water, sulfate)?;
    let buffered = estimate.buffered;
    let mut all_warnings = estimate.warnings;
    all_warnings.extend(warnings);

    Ok(ReservoirH2sEstimatorResult {
        h2s_ppm: buffered.solve.ppm,
        h2s_fugacity: pascals(buffered.solve.fugacity_bar * 1.0e5),
        siderite_stability_margin: buffered.siderite_margin,
        pyrite_stability_margin: buffered.pyrite_margin,
        buffer_consistent: buffered.siderite_margin > 0.0 && buffered.pyrite_margin > 0.0,
        converged: buffered.solve.converged,
        fe_carbonate_activity: fe,
        water_activity: water,
        warnings: all_warnings,
    })
}
