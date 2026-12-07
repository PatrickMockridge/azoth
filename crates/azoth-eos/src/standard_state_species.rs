//! `eos.standard_state_species` - one row of the standard-state thermochemistry table.
//!
//! Spec: `specs/calcs/eos/standard_state_species.toml`.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, joules_per_mole, joules_per_mole_kelvin, kelvins,
};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mineral_thermo as table;
use crate::results::StandardStateSpeciesResult;
use crate::spec_gen;

/// The standard-state thermochemistry of one species at a temperature and pressure.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-positive temperature or pressure, or a
///   non-finite input the range engine refuses.
/// * [`AzothError::InvalidInput`] on an unknown species or a non-finite result.
pub fn standard_state_species(
    species: &str,
    t: ThermodynamicTemperature,
    p: Pressure,
) -> Result<StandardStateSpeciesResult> {
    let spec = &spec_gen::STANDARD_STATE_SPECIES_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let Some(row) = table::species(species) else {
        return Err(AzothError::invalid_input(
            "species",
            format!("{species} is not one of the fifteen standard-state rows"),
        ));
    };
    let temperature = t.value;
    let pressure_bar = p.value / 1.0e5;

    let heat_capacity = table::heat_capacity(row, temperature);
    let enthalpy_change = table::enthalpy_change(row, temperature);
    let entropy = table::entropy(row, temperature);
    let apparent_gibbs_energy = table::apparent_gibbs_energy(row, temperature);
    let pressure_integral = table::pressure_integral(row, temperature, pressure_bar);
    let entropy_298 = table::entropy_298(row);
    let minimum_temperature = table::minimum_temperature(row);
    let maximum_temperature = table::maximum_temperature(row);

    if !heat_capacity.is_finite()
        || !enthalpy_change.is_finite()
        || !entropy.is_finite()
        || !apparent_gibbs_energy.is_finite()
        || !pressure_integral.is_finite()
        || !entropy_298.is_finite()
    {
        return Err(AzothError::invalid_input(
            "T",
            "the standard-state functions produced a non-finite value",
        ));
    }

    Ok(StandardStateSpeciesResult {
        heat_capacity: joules_per_mole_kelvin(heat_capacity),
        enthalpy_change: joules_per_mole(enthalpy_change),
        entropy: joules_per_mole_kelvin(entropy),
        apparent_gibbs_energy: joules_per_mole(apparent_gibbs_energy),
        pressure_integral: joules_per_mole(pressure_integral),
        formation_enthalpy_298: joules_per_mole(row.formation_enthalpy_298),
        entropy_298: joules_per_mole_kelvin(entropy_298),
        formation_enthalpy_uncertainty: row.formation_enthalpy_uncertainty.map(joules_per_mole),
        entropy_uncertainty: row.entropy_uncertainty.map(joules_per_mole_kelvin),
        minimum_temperature: kelvins(minimum_temperature),
        maximum_temperature: kelvins(maximum_temperature),
        within_data_range: table::is_within_data_range(row, temperature),
        metastable_liquid_reference: table::uses_metastable_liquid_reference(row, temperature),
        reference_phase: row.phase,
        pressure_model: row.pressure_model,
        source: row.source.to_string(),
        warnings,
    })
}
