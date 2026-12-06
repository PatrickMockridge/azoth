//! `eos.parahydrogen_normal_conversion_heat` - normal-to-equilibrium conversion heat.
//!
//! Spec: `specs/calcs/eos/parahydrogen_normal_conversion_heat.toml`.

use azoth_core::units::{ThermodynamicTemperature, joules_per_kilogram};
use azoth_core::{Result, apply_checks};

use crate::hydrogen_rotational::{
    MOLAR_MASS_H2, NORMAL_PARA_FRACTION, equilibrium_para_fraction, rotational_energy,
};
use crate::results::ParahydrogenNormalConversionHeatResult;
use crate::spec_gen;

/// The heat released when normal hydrogen converts to the equilibrium composition.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature.
pub fn parahydrogen_normal_conversion_heat(
    t: ThermodynamicTemperature,
) -> Result<ParahydrogenNormalConversionHeatResult> {
    let spec = &spec_gen::PARAHYDROGEN_NORMAL_CONVERSION_HEAT_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let initial = rotational_energy(t.value, NORMAL_PARA_FRACTION);
    let final_state = rotational_energy(t.value, equilibrium_para_fraction(t.value));

    Ok(ParahydrogenNormalConversionHeatResult {
        heat: joules_per_kilogram((initial - final_state) / MOLAR_MASS_H2),
        warnings,
    })
}
