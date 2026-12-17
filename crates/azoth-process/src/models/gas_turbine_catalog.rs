//! `process.gas_turbine_catalog` - one gas-turbine catalog entry by model name.
//!
//! Spec: `specs/models/process/gas_turbine_catalog.toml`. Ports
//! `GasTurbineCatalog.get(String)` and the `GasTurbineSpec` getters from the pinned
//! NeqSim jar.

use azoth_core::units::{Mass, MassRate, Power, ThermodynamicTemperature};
use azoth_core::units::{kelvins, kilograms_per_second, megawatts, tonnes, watts};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::executor::json::{scalar, warnings as wire_warnings};
use crate::model_gen;
use crate::powergeneration::{GasTurbineRow, gas_turbine_rows};

/// Result of `process.gas_turbine_catalog`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GasTurbineCatalogResult {
    /// `getModel()`.
    pub model: String,
    /// `getType().name()`.
    pub turbine_type: String,
    /// `getRatedPowerW()`, W.
    #[serde(serialize_with = "scalar")]
    pub rated_power: Power,
    /// `getRatedPowerMW()`, MW.
    #[serde(serialize_with = "scalar")]
    pub rated_power_mw: Power,
    /// `getHeatRateKJPerKWh()`, kJ/kWh, carried as the class's magnitude.
    pub heat_rate_kj_per_kwh: f64,
    /// `getIsoEfficiency()`, `3600 / heat_rate` or zero.
    pub iso_efficiency: f64,
    /// `getExhaustFlowKgPerS()`, kg/s.
    #[serde(serialize_with = "scalar")]
    pub exhaust_flow: MassRate,
    /// `getExhaustTemperatureK()`, K.
    #[serde(serialize_with = "scalar")]
    pub exhaust_temperature: ThermodynamicTemperature,
    /// `getNoxPpmDLE()`, ppm, carried as the class's magnitude.
    pub nox_ppm_dle: f64,
    /// `getMassTonnes()`, t.
    #[serde(serialize_with = "scalar")]
    pub mass: Mass,
    /// `getDescription()`.
    pub description: String,
    /// Caveats.
    #[serde(serialize_with = "wire_warnings")]
    pub warnings: Vec<Warning>,
}

/// The class's name normalisation: trim, lowercase, spaces and hyphens to underscores.
pub(crate) fn normalize_model(model: &str) -> String {
    model
        .trim()
        .to_lowercase()
        .replace(' ', "_")
        .replace('-', "_")
}

/// The row whose normalised model matches, preserving catalog order.
pub(crate) fn find_model(model: &str) -> Option<&'static GasTurbineRow> {
    let key = normalize_model(model);
    gas_turbine_rows()
        .iter()
        .find(|row| normalize_model(&row.model) == key)
}

/// The catalog row's rated power in watts, `MW * 1e6`.
pub(crate) fn rated_power_w(row: &GasTurbineRow) -> f64 {
    row.rated_power_mw * 1.0e6
}

/// `getIsoEfficiency()`, the class's `3600 / heatRate` with zero for a non-positive rate.
pub(crate) fn iso_efficiency(row: &GasTurbineRow) -> f64 {
    if row.heat_rate_kj_per_kwh <= 0.0 {
        0.0
    } else {
        3600.0 / row.heat_rate_kj_per_kwh
    }
}

/// The exhaust temperature in kelvin, `C + 273.15`.
pub(crate) fn exhaust_temperature_k(row: &GasTurbineRow) -> f64 {
    row.exhaust_t_c + 273.15
}

/// The catalog entry selected by model name.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a blank or unknown model name.
pub fn gas_turbine_catalog(model: &str) -> Result<GasTurbineCatalogResult> {
    let spec = &model_gen::GAS_TURBINE_CATALOG_SPEC;
    let mut warnings = Vec::new();
    apply_checks(spec.input_checks(), |_| None, &mut warnings)?;

    let Some(row) = find_model(model) else {
        return Err(AzothError::invalid_input(
            "model",
            format!("Unknown gas turbine model: {}", model.trim()),
        ));
    };

    let power_w = rated_power_w(row);
    Ok(GasTurbineCatalogResult {
        model: row.model.clone(),
        turbine_type: row.turbine_type.clone(),
        rated_power: watts(power_w),
        rated_power_mw: megawatts(power_w / 1.0e6),
        heat_rate_kj_per_kwh: row.heat_rate_kj_per_kwh,
        iso_efficiency: iso_efficiency(row),
        exhaust_flow: kilograms_per_second(row.exhaust_flow_kg_s),
        exhaust_temperature: kelvins(exhaust_temperature_k(row)),
        nox_ppm_dle: row.nox_ppm_dle,
        mass: tonnes(row.mass_tonnes),
        description: row.description.clone(),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::{GasTurbineRow, iso_efficiency};

    #[test]
    fn the_efficiency_branch_is_zero_for_a_non_positive_heat_rate() {
        let row = GasTurbineRow {
            model: "test".to_string(),
            turbine_type: "INDUSTRIAL".to_string(),
            rated_power_mw: 1.0,
            heat_rate_kj_per_kwh: 0.0,
            exhaust_flow_kg_s: 1.0,
            exhaust_t_c: 500.0,
            nox_ppm_dle: 15.0,
            mass_tonnes: 1.0,
            description: "test".to_string(),
        };
        assert_eq!(iso_efficiency(&row), 0.0);
    }
}
