//! `eos.parahydrogen_conversion_heat` - the heat between two para fractions.
//!
//! Spec: `specs/calcs/eos/parahydrogen_conversion_heat.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::{MOLAR_MASS_H2, rotational_energy};
use crate::results::ParahydrogenConversionHeatResult;
use crate::spec_gen;

/// The heat released when hydrogen converts between two para fractions at `t`.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a fraction outside `[0, 1]` or a
///   non-positive temperature.
pub fn parahydrogen_conversion_heat(
    initial_para_fraction: f64,
    final_para_fraction: f64,
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenConversionHeatResult> {
    let spec = &spec_gen::PARAHYDROGEN_CONVERSION_HEAT_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "initial_para_fraction" => Some(initial_para_fraction),
            "final_para_fraction" => Some(final_para_fraction),
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let initial = rotational_energy(t.value, initial_para_fraction);
    let final_state = rotational_energy(t.value, final_para_fraction);

    Ok(ParahydrogenConversionHeatResult {
        heat: joules_per_kilogram((initial - final_state) / MOLAR_MASS_H2),
        warnings,
    })
}
