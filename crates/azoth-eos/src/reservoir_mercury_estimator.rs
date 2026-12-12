//! `eos.reservoir_mercury_estimator` - the reservoir mercury limits.
//!
//! Spec: `specs/models/eos/reservoir_mercury_estimator.toml`. NeqSim's
//! `ReservoirMercuryEstimator` treats mercury as a dilute solute: a trace flash gives the
//! mercury fugacity coefficient in each phase, a sulfide and a liquid-mercury reaction give
//! the limiting mercury fugacities, and their product with the summed `beta/(phi P)` is
//! the whole-fluid content at each limit. The sulfide limit's temperature inverse is
//! `eos.reservoir_mercury_saturation_temperature`.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, Result, Warning, WarningCode, apply_checks};

use crate::mineral_gas_solve::{
    H2S_SEED, ReservoirFluid, TRACE_MOLE_FRACTION, buffered_h2s, coefficient, gas_species,
    mercury_concentration, reaction_warnings,
};
use crate::mineral_thermo as table;
use crate::model_gen;
use crate::results::ReservoirMercuryEstimatorResult;
use crate::tp_multiflash::tp_multiflash;

/// Below this temperature the sulfide equilibrium is slow, K.
const KINETIC_LIMIT_TEMPERATURE: f64 = 333.15;
/// The mercury mole fraction above which the dilute treatment is approximate.
const DILUTE_LIMIT: f64 = 1.0e-3;
/// The Fe-carbonate activity calibrated to the Haaland et al. (1999) NCS correlation.
pub(crate) const NCS_CALIBRATED_FE_CARBONATE_ACTIVITY: f64 = 0.38;

/// The estimator's settings, resolved from the spec's optional inputs.
pub(crate) struct Settings {
    /// `cinnabar` or `metacinnabar`.
    pub(crate) sulfide_phase: &'static str,
    /// `pyrite_siderite_buffer` or `fluid`.
    pub(crate) basis: &'static str,
    /// The HgS activity.
    pub(crate) mercury_sulfide_activity: f64,
    /// The FeCO3 activity.
    pub(crate) fe_carbonate_activity: f64,
    /// The water activity.
    pub(crate) water_activity: f64,
}

/// Resolves the optional enums and activities to the class's defaults.
pub(crate) fn settings(
    sulfide_phase: Option<&str>,
    hydrogen_sulfide_basis: Option<&str>,
    mercury_sulfide_activity: Option<f64>,
    fe_carbonate_activity: Option<f64>,
    water_activity: Option<f64>,
) -> Result<Settings> {
    let sulfide_phase = match sulfide_phase.unwrap_or("cinnabar") {
        "cinnabar" => "cinnabar",
        "metacinnabar" => "metacinnabar",
        other => {
            return Err(AzothError::invalid_input(
                "sulfide_phase",
                format!(
                    "{other:?} is not a mercury sulfide polymorph; use 'cinnabar' or 'metacinnabar'"
                ),
            ));
        }
    };
    let basis = match hydrogen_sulfide_basis.unwrap_or("pyrite_siderite_buffer") {
        "pyrite_siderite_buffer" => "pyrite_siderite_buffer",
        "fluid" => "fluid",
        other => {
            return Err(AzothError::invalid_input(
                "hydrogen_sulfide_basis",
                format!("{other:?} is not an H2S basis; use 'pyrite_siderite_buffer' or 'fluid'"),
            ));
        }
    };
    Ok(Settings {
        sulfide_phase,
        basis,
        mercury_sulfide_activity: mercury_sulfide_activity.unwrap_or(1.0),
        fe_carbonate_activity: fe_carbonate_activity
            .unwrap_or(NCS_CALIBRATED_FE_CARBONATE_ACTIVITY),
        water_activity: water_activity.unwrap_or(1.0),
    })
}

/// One mercury estimate.
pub(crate) struct Estimate {
    /// The whole-fluid mercury mole fraction at the sulfide limit.
    pub(crate) sulfide_limit: f64,
    /// The whole-fluid mercury mole fraction at the liquid-mercury limit.
    pub(crate) liquid_limit: f64,
    /// The given content, when the fluid carried one.
    pub(crate) measured: Option<f64>,
    /// The sulfide limit's mercury fugacity, bar.
    pub(crate) sulfide_fugacity_bar: f64,
    /// The liquid-mercury limit's mercury fugacity, bar.
    pub(crate) liquid_fugacity_bar: f64,
    /// The trace mercury fugacity coefficient in the reference phase.
    pub(crate) mercury_fugacity_coefficient: f64,
    /// The log10 uncertainty of the sulfide limit.
    pub(crate) log10_uncertainty: f64,
    /// The H2S fugacity used, bar.
    pub(crate) h2s_fugacity_bar: f64,
    /// The H2S content used, ppm.
    pub(crate) h2s_ppm: f64,
    /// The class's warning list.
    pub(crate) warnings: Vec<Warning>,
}

/// The sulfide reaction for the settings.
fn sulfide_reaction(settings: &Settings) -> Result<&'static table::Reaction> {
    let key = match (settings.sulfide_phase, settings.basis) {
        ("metacinnabar", "pyrite_siderite_buffer") => "metacinnabar-pyrite-siderite",
        ("metacinnabar", _) => "metacinnabar-methane",
        (_, "pyrite_siderite_buffer") => "cinnabar-pyrite-siderite",
        _ => "cinnabar-methane",
    };
    table::reaction(&table::HG_REACTIONS, key)
        .ok_or_else(|| AzothError::invalid_input("components", "the mercury reaction is missing"))
}

/// The class's estimate, with the fluid built from the caller's composition.
pub(crate) fn estimate(
    input: &ReservoirFluid,
    buffer_fluid: &ReservoirFluid,
    settings: &Settings,
    measured: Option<f64>,
) -> Result<Estimate> {
    for name in ["methane", "CO2"] {
        if !input.has(name) {
            return Err(AzothError::invalid_input(
                "components",
                "Fluid must contain methane and CO2",
            ));
        }
    }
    let mercury = input.index("mercury")?;
    let h2s_is_positive = input
        .names
        .iter()
        .position(|candidate| candidate == "H2S")
        .is_some_and(|index| input.z[index].is_finite() && input.z[index] > 0.0);
    if settings.basis == "fluid" && !h2s_is_positive {
        return Err(AzothError::invalid_input(
            "components",
            "Fluid must contain H2S when the H2S basis is the fluid; use the \
             pyrite-siderite buffer otherwise",
        ));
    }
    // The trace replacement keeps the other components' amounts and sets mercury to
    // `TRACE * (N - n_Hg)`, on the unit basis. The work composition is renormalised so
    // every fraction stays positive, which UMR-PRU-MC requires.
    let measured_z = measured.unwrap_or(0.0);
    let other_total = 1.0 - measured_z;
    let trace_moles = TRACE_MOLE_FRACTION * other_total;
    let total = other_total + trace_moles;
    let other_sum: f64 = input
        .z
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != mercury)
        .map(|(_, value)| *value)
        .sum();
    let mut trace_z: Vec<f64> = input
        .z
        .iter()
        .enumerate()
        .map(|(index, value)| {
            if index == mercury {
                0.0
            } else {
                value / other_sum * other_total / total
            }
        })
        .collect();
    trace_z[mercury] = trace_moles / total;
    let work = input.with_z(&trace_z);

    let flash = tp_multiflash(&work.mixture, work.temperature, work.pressure, &work.z)?;
    let reference = work.reference_phase(&flash)?;

    let mut fugacities: Vec<(&'static str, f64)> = Vec::new();
    for gas in ["methane", "CO2", "H2S"] {
        if gas == "H2S" && settings.basis != "fluid" {
            continue;
        }
        let index = work.index(gas)?;
        fugacities.push((gas, work.fugacity_bar(&flash, reference, index)?));
    }
    let gas_fugacity = |name: &str| -> Result<f64> {
        fugacities
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, value)| *value)
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    format!("the sulfide limit needs the {name} fugacity of the fluid"),
                )
            })
    };

    let mercury_phi = flash.ln_phi[reference][mercury].exp();
    if !mercury_phi.is_finite() || mercury_phi <= 0.0 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "the trace flash gives mercury a fugacity coefficient of {mercury_phi}; a \
                 positive finite one is needed"
            ),
        ));
    }
    let pressure_bar = work.pressure_bar();
    let mut content_per_fugacity = 0.0;
    for phase in 0..flash.phase_count as usize {
        let phi = flash.ln_phi[phase]
            .get(mercury)
            .ok_or_else(|| {
                AzothError::invalid_input(
                    "components",
                    "a flashed phase has no mercury fugacity coefficient",
                )
            })?
            .exp();
        if !phi.is_finite() || phi <= 0.0 {
            return Err(AzothError::invalid_input(
                "components",
                format!(
                    "the trace flash gives phase {phase} a mercury fugacity coefficient of \
                     {phi}; a positive finite one is needed"
                ),
            ));
        }
        content_per_fugacity += flash.phase_fractions[phase] / (phi * pressure_bar);
    }

    let sulfide = sulfide_reaction(settings)?;
    let mut activities: Vec<(&str, f64)> = Vec::new();
    if settings.basis == "pyrite_siderite_buffer" {
        activities.push(("siderite", settings.fe_carbonate_activity));
    }
    activities.push(("water", settings.water_activity));
    activities.push((settings.sulfide_phase, settings.mercury_sulfide_activity));
    let mut others: Vec<(&'static str, f64)> = Vec::new();
    for gas in gas_species(sulfide) {
        if gas == "mercury" {
            continue;
        }
        others.push((gas, gas_fugacity(gas)?));
    }
    let sulfide_ln_fugacity = table::ln_equilibrium_gas_fugacity(
        sulfide,
        "mercury",
        &others,
        &activities,
        work.temperature.value,
        pressure_bar,
    )
    .ok_or_else(|| {
        AzothError::invalid_input(
            "components",
            "the sulfide limit has no mercury answer at this state",
        )
    })?;
    let sulfide_fugacity_bar = sulfide_ln_fugacity.exp();

    let liquid = table::reaction(&table::HG_REACTIONS, "liquid-mercury")
        .ok_or_else(|| AzothError::invalid_input("components", "the liquid reaction is missing"))?;
    let liquid_fugacity_bar = table::ln_equilibrium_gas_fugacity(
        liquid,
        "mercury",
        &[],
        &[],
        work.temperature.value,
        pressure_bar,
    )
    .ok_or_else(|| {
        AzothError::invalid_input("components", "the liquid-mercury limit has no answer")
    })?
    .exp();

    let sulfide_limit = sulfide_fugacity_bar * content_per_fugacity;
    let liquid_limit = liquid_fugacity_bar * content_per_fugacity;

    let (h2s_fugacity_bar, h2s_ppm, buffer_consistent) = if settings.basis == "fluid" {
        (
            gas_fugacity("H2S")?,
            input.z[input.index("H2S")?] * 1.0e6,
            true,
        )
    } else {
        let buffered = buffered_h2s(
            buffer_fluid,
            settings.fe_carbonate_activity,
            settings.water_activity,
        )?;
        let consistent = buffered.siderite_margin > 0.0 && buffered.pyrite_margin > 0.0;
        (buffered.solve.fugacity_bar, buffered.solve.ppm, consistent)
    };

    let temperature = work.temperature.value;
    let mut warnings = reaction_warnings(sulfide, temperature);
    if settings.basis == "pyrite_siderite_buffer" && !buffer_consistent {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Pyrite and Fe-carbonate are not both stable at these conditions: the buffered \
             H2S fugacity, and with it the sulfide limit, does not apply",
        ));
    }
    if sulfide_limit > liquid_limit {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Mercury sulfide is not stable relative to liquid mercury at these conditions: \
             the liquid mercury limit applies",
        ));
    }
    if sulfide_limit.min(liquid_limit) > DILUTE_LIMIT {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Mercury limit above 0.1 mol %: the dilute-solution treatment is approximate",
        ));
    }
    if temperature < KINETIC_LIMIT_TEMPERATURE {
        warnings.push(Warning::new(
            WarningCode::OutOfValidRange,
            "Below about 60 C the sulfide equilibrium is slow; a fluid that cooled after \
             charge can hold more mercury than the sulfide limit at the present temperature",
        ));
    }
    warnings.push(Warning::new(
        WarningCode::OutOfValidRange,
        "The sulfide and liquid values are upper limits; the actual mercury content is at \
         or below the lower limit and is set by supply from the source rock when the limit \
         is high",
    ));

    let log10_uncertainty =
        table::log10_k_uncertainty(sulfide, temperature) / coefficient(sulfide, "mercury")?.abs();

    Ok(Estimate {
        sulfide_limit,
        liquid_limit,
        measured,
        sulfide_fugacity_bar,
        liquid_fugacity_bar,
        mercury_fugacity_coefficient: mercury_phi,
        log10_uncertainty,
        h2s_fugacity_bar,
        h2s_ppm,
        warnings,
    })
}

/// Seeds an absent or zero component at a trace amount, renormalising the rest.
fn seed_component(
    names: &mut Vec<&str>,
    composition: &mut Vec<f64>,
    name: &'static str,
    amount: f64,
) {
    match names.iter().position(|candidate| *candidate == name) {
        Some(index) if composition[index] == 0.0 => {
            let scale = 1.0 / (1.0 + amount);
            for value in composition.iter_mut() {
                *value *= scale;
            }
            composition[index] = amount * scale;
        }
        Some(_) => {}
        None => {
            let scale = 1.0 / (1.0 + amount);
            for value in composition.iter_mut() {
                *value *= scale;
            }
            names.push(name);
            composition.push(amount * scale);
        }
    }
}

/// The caller's components with zero fractions dropped. A zero-fraction component
/// contributes nothing, and a UMR-PRU-MC mixture is undefined with one.
fn positive_components<'a>(components: &[&'a str], z: &[f64]) -> Result<(Vec<&'a str>, Vec<f64>)> {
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
    let mut names: Vec<&'a str> = Vec::new();
    let mut composition: Vec<f64> = Vec::new();
    for (name, value) in components.iter().zip(z) {
        if *value > 0.0 {
            names.push(*name);
            composition.push(*value);
        }
    }
    Ok((names, composition))
}

/// The composition the trace flash uses: the caller's positive components plus mercury,
/// seeded when the class adds it. H2S is absent unless the caller supplied it, so the
/// trace flash matches the class's own work fluid.
pub(crate) fn measurement_components<'a>(
    components: &[&'a str],
    z: &[f64],
) -> Result<(Vec<&'a str>, Vec<f64>)> {
    let (mut names, mut composition) = positive_components(components, z)?;
    seed_component(&mut names, &mut composition, "mercury", TRACE_MOLE_FRACTION);
    Ok((names, composition))
}

/// The composition the nested H2S buffer solve uses: the measurement composition plus
/// H2S, seeded when the class adds it.
pub(crate) fn buffer_components<'a>(
    components: &[&'a str],
    z: &[f64],
) -> Result<(Vec<&'a str>, Vec<f64>)> {
    let (mut names, mut composition) = positive_components(components, z)?;
    seed_component(&mut names, &mut composition, "mercury", TRACE_MOLE_FRACTION);
    seed_component(&mut names, &mut composition, "H2S", H2S_SEED);
    Ok((names, composition))
}

/// The caller's mercury content, before the work composition seeds a trace.
pub(crate) fn caller_measured(components: &[&str], z: &[f64]) -> Option<f64> {
    let index = components
        .iter()
        .position(|candidate| *candidate == "mercury")?;
    let value = z[index];
    if value > 0.0 {
        Some(value / z.iter().sum::<f64>())
    } else {
        None
    }
}

/// The mercury limits of a reservoir fluid.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the fluid lacks methane or CO2, lacks H2S on the
///   fluid basis, an enum is unknown, or a name is not in the databank.
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, or an activity
///   outside `(0, 1]`.
/// * Whatever the flash refuses.
#[allow(non_snake_case, clippy::too_many_arguments)] // `T`, `P` and the spec's list
pub fn reservoir_mercury_estimator(
    components: &[&str],
    eos: &str,
    T: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    sulfide_phase: Option<&str>,
    hydrogen_sulfide_basis: Option<&str>,
    mercury_sulfide_activity: Option<f64>,
    fe_carbonate_activity: Option<f64>,
    water_activity: Option<f64>,
) -> Result<ReservoirMercuryEstimatorResult> {
    let spec = &model_gen::RESERVOIR_MERCURY_ESTIMATOR_SPEC;
    let settings = settings(
        sulfide_phase,
        hydrogen_sulfide_basis,
        mercury_sulfide_activity,
        fe_carbonate_activity,
        water_activity,
    )?;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            "mercury_sulfide_activity" => Some(settings.mercury_sulfide_activity),
            "fe_carbonate_activity" => Some(settings.fe_carbonate_activity),
            "water_activity" => Some(settings.water_activity),
            _ => None,
        },
        &mut warnings,
    )?;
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
    let measured = caller_measured(components, z);
    let (measure_names, measure_z) = measurement_components(components, z)?;
    let (buffer_names, buffer_z) = buffer_components(components, z)?;
    let measure_fluid = ReservoirFluid::new(&measure_names, eos, T, P, &measure_z)?;
    let buffer_fluid = ReservoirFluid::new(&buffer_names, eos, T, P, &buffer_z)?;
    let estimate = estimate(&measure_fluid, &buffer_fluid, &settings, measured)?;
    let mut all_warnings = estimate.warnings;
    all_warnings.extend(warnings);

    let controlling_phase = if estimate.liquid_limit < estimate.sulfide_limit {
        "liquid_mercury".to_string()
    } else {
        settings.sulfide_phase.to_string()
    };
    let limit = estimate.sulfide_limit.min(estimate.liquid_limit);
    let conversion = |value: f64, unit: &str| -> f64 {
        mercury_concentration(value, unit)
            .expect("the estimator's own concentration units are supported")
    };
    Ok(ReservoirMercuryEstimatorResult {
        sulfide_limit: estimate.sulfide_limit,
        liquid_limit: estimate.liquid_limit,
        limit,
        controlling_phase,
        has_measured: estimate.measured.is_some(),
        measured: estimate.measured,
        sulfide_saturation_index: estimate
            .measured
            .map(|value| (value / estimate.sulfide_limit).log10()),
        liquid_saturation_index: estimate
            .measured
            .map(|value| (value / estimate.liquid_limit).log10()),
        apparent_hgs_activity: estimate
            .measured
            .map(|value| settings.mercury_sulfide_activity * value / estimate.sulfide_limit),
        sulfide_mercury_fugacity: pascals(estimate.sulfide_fugacity_bar * 1.0e5),
        liquid_mercury_fugacity: pascals(estimate.liquid_fugacity_bar * 1.0e5),
        mercury_fugacity_coefficient: estimate.mercury_fugacity_coefficient,
        sulfide_limit_log10_uncertainty: estimate.log10_uncertainty,
        h2s_fugacity: pascals(estimate.h2s_fugacity_bar * 1.0e5),
        h2s_ppm: estimate.h2s_ppm,
        mercury_sulfide_activity: settings.mercury_sulfide_activity,
        sulfide_limit_ug_sm3: conversion(estimate.sulfide_limit, "ug/Sm3"),
        sulfide_limit_ug_nm3: conversion(estimate.sulfide_limit, "ug/Nm3"),
        sulfide_limit_ppb: conversion(estimate.sulfide_limit, "ppb"),
        liquid_limit_ug_sm3: conversion(estimate.liquid_limit, "ug/Sm3"),
        liquid_limit_ug_nm3: conversion(estimate.liquid_limit, "ug/Nm3"),
        liquid_limit_ppb: conversion(estimate.liquid_limit, "ppb"),
        limit_ug_sm3: conversion(limit, "ug/Sm3"),
        limit_ug_nm3: conversion(limit, "ug/Nm3"),
        limit_ppb: conversion(limit, "ppb"),
        warnings: all_warnings,
    })
}
