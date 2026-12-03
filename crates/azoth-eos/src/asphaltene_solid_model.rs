//! `eos.asphaltene_solid_model` - the calibrated solid asphaltene model's fugacities,
//! supersaturation and precipitated fraction at a state.
//!
//! Spec: `specs/models/eos/asphaltene_solid_model.toml`. The fluid and the interaction
//! law are `crate::asphaltene_solid`'s.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::asphaltene_solid::{
    AsphalteneComponent, cubic_from, precipitated_fraction, supersaturation,
};
use crate::results::AsphalteneSolidModelResult;

/// The model's observables at a temperature and pressure.
///
/// # Errors
/// [`azoth_core::AzothError`] for a fluid without exactly one asphaltene, an unstated
/// constant, a non-positive exponent, or a state at which no finite asphaltene
/// fugacity exists.
#[allow(clippy::too_many_arguments)] // the signature is the spec's inputs
pub fn asphaltene_solid_model(
    components: &[AsphalteneComponent],
    eos: &str,
    asphaltene_component: Option<&str>,
    kij_exponent: Option<f64>,
    solid_molar_volume: f64,
    solid_enthalpy: Option<f64>,
    ln_reference_fugacity: f64,
    reference_temperature: ThermodynamicTemperature,
    reference_pressure: Pressure,
    temperature: ThermodynamicTemperature,
    pressure: Pressure,
) -> Result<AsphalteneSolidModelResult> {
    let cubic = cubic_from(eos)?;
    let exponent = kij_exponent.unwrap_or(1.0);
    if !(exponent > 0.0) || !exponent.is_finite() {
        return Err(azoth_core::AzothError::invalid_input(
            "kij_exponent",
            "the interaction exponent must be finite and positive",
        ));
    }
    let asphaltene = crate::asphaltene_solid::asphaltene_index(components, asphaltene_component)?;
    let t = temperature.value;
    let p = pressure.value;
    let reference_t = reference_temperature.value;
    let reference_p = reference_pressure.value;
    let enthalpy = solid_enthalpy.unwrap_or(0.0);

    let (ln_fluid, ln_solid, supersaturation_value, split) = supersaturation(
        components,
        cubic,
        exponent,
        asphaltene,
        t,
        p,
        ln_reference_fugacity,
        solid_molar_volume,
        enthalpy,
        reference_t,
        reference_p,
    )?;
    let fraction = precipitated_fraction(
        components,
        cubic,
        exponent,
        asphaltene,
        t,
        p,
        ln_reference_fugacity,
        solid_molar_volume,
        enthalpy,
        reference_t,
        reference_p,
    )?;

    Ok(AsphalteneSolidModelResult {
        ln_asphaltene_fugacity: ln_fluid,
        ln_solid_fugacity: ln_solid,
        supersaturation: supersaturation_value,
        precipitated_fraction: fraction,
        asphaltene_liquid_split: split,
        warnings: Vec::new(),
    })
}
