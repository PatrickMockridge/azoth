//! `eos.asphaltene_solid_onset` - the calibrated solid asphaltene model's onset-pressure
//! scan.
//!
//! Spec: `specs/models/eos/asphaltene_solid_onset.toml`. The fluid and the scan are
//! `crate::asphaltene_solid`'s.

use azoth_core::Result;
use azoth_core::units::{Pressure, ThermodynamicTemperature};

use crate::asphaltene_solid::{AsphalteneComponent, cubic_from, onset_pressures};
use crate::results::AsphalteneSolidOnsetResult;

/// The upper and lower onset pressures of a fluid.
///
/// # Errors
/// [`azoth_core::AzothError`] for a fluid without exactly one asphaltene, an unstated
/// constant, a non-positive step or minimum pressure, or a maximum not above the
/// minimum.
#[allow(clippy::too_many_arguments)] // the signature is the spec's inputs
pub fn asphaltene_solid_onset(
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
    maximum_pressure: Pressure,
    minimum_pressure: Pressure,
    pressure_step: Pressure,
) -> Result<AsphalteneSolidOnsetResult> {
    let cubic = cubic_from(eos)?;
    let exponent = kij_exponent.unwrap_or(1.0);
    if !(exponent > 0.0) || !exponent.is_finite() {
        return Err(azoth_core::AzothError::invalid_input(
            "kij_exponent",
            "the interaction exponent must be finite and positive",
        ));
    }
    let asphaltene = crate::asphaltene_solid::asphaltene_index(components, asphaltene_component)?;
    let (upper, lower, unstable) = onset_pressures(
        components,
        cubic,
        exponent,
        asphaltene,
        temperature.value,
        maximum_pressure.value,
        minimum_pressure.value,
        pressure_step.value,
        ln_reference_fugacity,
        solid_molar_volume,
        solid_enthalpy.unwrap_or(0.0),
        reference_temperature.value,
        reference_pressure.value,
    )?;
    Ok(AsphalteneSolidOnsetResult {
        upper_onset_pressure: upper,
        lower_onset_pressure: lower,
        unstable_at_maximum_pressure: unstable,
        warnings: Vec::new(),
    })
}
