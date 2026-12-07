//! `eos.mineral_mercury_buffer` - the mercury fugacity a catalogued assemblage allows.
//!
//! Spec: `specs/calcs/eos/mineral_mercury_buffer.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, joules_per_mole, joules_per_mole_kelvin, pascals,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mineral_thermo as table;
use crate::mineral_thermo::SpeciesPhase;
use crate::results::MineralMercuryBufferResult;
use crate::spec_gen;

/// The buffered gas.
const TARGET: &str = "mercury";

/// The input that carries a gas's fugacity.
fn gas_input(gas: &str) -> Option<&'static str> {
    match gas {
        "methane" => Some("fugacity_methane"),
        "CO2" => Some("fugacity_co2"),
        "H2S" => Some("fugacity_h2s"),
        "hydrogen" => Some("fugacity_hydrogen"),
        _ => None,
    }
}

/// The input that carries a condensed species' activity.
fn activity_input(species: &str) -> Option<&'static str> {
    match species {
        "water" => Some("activity_water"),
        "siderite" => Some("activity_siderite"),
        "pyrite" => Some("activity_pyrite"),
        "cinnabar" => Some("activity_cinnabar"),
        "metacinnabar" => Some("activity_metacinnabar"),
        "liquid mercury" => Some("activity_liquid_mercury"),
        _ => None,
    }
}

/// One catalogue reaction's allowed mercury fugacity.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, a
///   non-positive activity, or a non-finite input the range engine refuses.
/// * [`AzothError::InvalidInput`] on an unknown buffer key, a missing or non-positive
///   fugacity for a gas the selected reaction carries, an activity for a species it does
///   not contain, or a non-finite result.
#[allow(clippy::too_many_arguments)]
pub fn mineral_mercury_buffer(
    buffer: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
    fugacity_methane: Option<Pressure>,
    fugacity_co2: Option<Pressure>,
    fugacity_h2s: Option<Pressure>,
    fugacity_hydrogen: Option<Pressure>,
    activity_water: Option<f64>,
    activity_siderite: Option<f64>,
    activity_pyrite: Option<f64>,
    activity_cinnabar: Option<f64>,
    activity_metacinnabar: Option<f64>,
    activity_liquid_mercury: Option<f64>,
) -> Result<MineralMercuryBufferResult> {
    let spec = &spec_gen::MINERAL_MERCURY_BUFFER_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "activity_water" => Some(activity_water.unwrap_or(1.0)),
            "activity_siderite" => Some(activity_siderite.unwrap_or(1.0)),
            "activity_pyrite" => Some(activity_pyrite.unwrap_or(1.0)),
            "activity_cinnabar" => Some(activity_cinnabar.unwrap_or(1.0)),
            "activity_metacinnabar" => Some(activity_metacinnabar.unwrap_or(1.0)),
            "activity_liquid_mercury" => Some(activity_liquid_mercury.unwrap_or(1.0)),
            _ => None,
        },
        &mut warnings,
    )?;

    let Some(reaction) = table::reaction(&table::HG_REACTIONS, buffer) else {
        return Err(AzothError::invalid_input(
            "buffer",
            format!("{buffer} is not one of the seven catalogued mercury buffers"),
        ));
    };
    let temperature = t.value;
    let pressure_bar = p.value / 1.0e5;

    let supplied_gas = |name: &str| -> Option<f64> {
        match name {
            "methane" => fugacity_methane.map(|value| value.value / 1.0e5),
            "CO2" => fugacity_co2.map(|value| value.value / 1.0e5),
            "H2S" => fugacity_h2s.map(|value| value.value / 1.0e5),
            "hydrogen" => fugacity_hydrogen.map(|value| value.value / 1.0e5),
            _ => None,
        }
    };
    let mut other_fugacities: Vec<(&str, f64)> = Vec::new();
    for component in reaction.components {
        let Some(row) = table::species(component.species) else {
            return Err(AzothError::invalid_input(
                "buffer",
                "the catalogue names a species the table does not carry",
            ));
        };
        if row.phase != SpeciesPhase::IdealGas || row.name == TARGET {
            continue;
        }
        let field = gas_input(row.name).ok_or_else(|| {
            AzothError::invalid_input(
                "buffer",
                format!(
                    "the catalogue carries a gas the calculation cannot name: {}",
                    row.name
                ),
            )
        })?;
        let Some(value) = supplied_gas(row.name) else {
            return Err(AzothError::invalid_input(
                field,
                format!(
                    "the selected buffer carries {}; a positive fugacity is required",
                    row.name
                ),
            ));
        };
        if !value.is_finite() || value <= 0.0 {
            return Err(AzothError::invalid_input(
                field,
                "a gas fugacity must be finite and positive",
            ));
        }
        other_fugacities.push((row.name, value));
    }

    let mut activities: Vec<(&str, f64)> = Vec::new();
    let supplied_activities: [(&str, Option<f64>); 6] = [
        ("water", activity_water),
        ("siderite", activity_siderite),
        ("pyrite", activity_pyrite),
        ("cinnabar", activity_cinnabar),
        ("metacinnabar", activity_metacinnabar),
        ("liquid mercury", activity_liquid_mercury),
    ];
    for (name, value) in supplied_activities {
        let Some(value) = value else {
            continue;
        };
        let carried = table::component(reaction, name).is_some_and(|component| {
            table::species(component.species).is_some_and(|row| row.phase != SpeciesPhase::IdealGas)
        });
        if !carried {
            return Err(AzothError::invalid_input(
                activity_input(name).unwrap_or("activity"),
                format!("the selected buffer does not contain {name}"),
            ));
        }
        activities.push((name, value));
    }

    let ln_k = table::ln_k(reaction, temperature);
    let log10_k = table::log10_k(reaction, temperature);
    let log10_k_uncertainty = table::log10_k_uncertainty(reaction, temperature);
    let standard_gibbs_energy = table::standard_gibbs_energy_of_reaction(reaction, temperature);
    let standard_enthalpy = table::standard_enthalpy_of_reaction(reaction, temperature);
    let standard_entropy = table::standard_entropy_of_reaction(reaction, temperature);
    let condensed_pressure_correction =
        table::condensed_pressure_correction(reaction, temperature, pressure_bar);
    let ln_fugacity_quotient = table::ln_equilibrium_gas_fugacity_quotient(
        reaction,
        &activities,
        temperature,
        pressure_bar,
    );
    let ln_fugacity = table::ln_equilibrium_gas_fugacity(
        reaction,
        TARGET,
        &other_fugacities,
        &activities,
        temperature,
        pressure_bar,
    )
    .ok_or_else(|| {
        AzothError::invalid_input(
            "buffer",
            "the catalogue reaction does not carry mercury as a gas",
        )
    })?;
    let enthalpy_per_mole_mercury = table::enthalpy_per_mole(reaction, TARGET, temperature)
        .ok_or_else(|| {
            AzothError::invalid_input("buffer", "the reaction does not carry mercury")
        })?;
    let fugacity = ln_fugacity.exp();
    let vapour_pressure = table::mercury_vapour_pressure(temperature);

    if !ln_k.is_finite()
        || !ln_fugacity.is_finite()
        || !fugacity.is_finite()
        || !vapour_pressure.is_finite()
        || !standard_gibbs_energy.is_finite()
        || !standard_enthalpy.is_finite()
        || !standard_entropy.is_finite()
    {
        return Err(AzothError::invalid_input(
            "buffer",
            "the buffer arithmetic produced a non-finite value",
        ));
    }

    Ok(MineralMercuryBufferResult {
        ln_k,
        log10_k,
        log10_k_uncertainty,
        standard_gibbs_energy: joules_per_mole(standard_gibbs_energy),
        standard_enthalpy: joules_per_mole(standard_enthalpy),
        standard_entropy: joules_per_mole_kelvin(standard_entropy),
        condensed_pressure_correction,
        ln_fugacity_quotient,
        ln_fugacity,
        fugacity: pascals(fugacity * 1.0e5),
        enthalpy_per_mole_mercury: joules_per_mole(enthalpy_per_mole_mercury),
        mercury_vapour_pressure: pascals(vapour_pressure * 1.0e5),
        gas_mole_change: table::gas_mole_change(reaction),
        within_data_range: table::reaction_within_data_range(reaction, temperature),
        metastable_liquid_reference: table::reaction_uses_metastable_liquid(reaction, temperature),
        uncertainty_complete: table::species_without_uncertainty(reaction).is_empty(),
        warnings,
    })
}
