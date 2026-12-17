//! `process.gas_turbine_best_fit` - the smallest catalog unit covering a power demand.
//!
//! Spec: `specs/models/process/gas_turbine_best_fit.toml`. Ports
//! `GasTurbineCatalog.findBestFit(double, double)` and its three-argument overload
//! from the pinned NeqSim jar.

use azoth_core::units::{Mass, MassRate, Power, ThermodynamicTemperature};
use azoth_core::units::{kelvins, kilograms_per_second, megawatts, tonnes, watts};
use azoth_core::{AzothError, Result, Warning, apply_checks};
use serde::Serialize;

use crate::executor::json::{scalar, warnings as wire_warnings};
use crate::model_gen;
use crate::powergeneration::{GasTurbineRow, gas_turbine_rows};

use super::gas_turbine_catalog::{exhaust_temperature_k, iso_efficiency, rated_power_w};

/// Result of `process.gas_turbine_best_fit`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GasTurbineBestFitResult {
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

fn sorted_by_power() -> Vec<&'static GasTurbineRow> {
    let mut sorted: Vec<&GasTurbineRow> = gas_turbine_rows().iter().collect();
    sorted.sort_by(|a, b| rated_power_w(a).total_cmp(&rated_power_w(b)));
    sorted
}

/// The first catalog entry with rated power at least `demand * redundancy`; when none
/// fits and `return_largest_if_none_fits` is set, the largest entry.
///
/// # Errors
/// [`AzothError::InvalidInput`] when no entry covers the target and the fallback flag
/// is false: the class's `null` return.
pub fn gas_turbine_best_fit(
    demand: Power,
    redundancy_factor: f64,
    return_largest_if_none_fits: bool,
) -> Result<GasTurbineBestFitResult> {
    let spec = &model_gen::GAS_TURBINE_BEST_FIT_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "demand" => Some(demand.value),
            "redundancy_factor" => Some(redundancy_factor),
            _ => None,
        },
        &mut warnings,
    )?;

    let sorted = sorted_by_power();
    let selected = if demand.value <= 0.0 || redundancy_factor <= 0.0 {
        None
    } else {
        let target = demand.value * redundancy_factor;
        sorted
            .iter()
            .copied()
            .find(|row| rated_power_w(row) >= target)
    };
    let selected = match selected {
        Some(row) => Some(row),
        None if return_largest_if_none_fits => sorted.last().copied(),
        None => None,
    };
    let Some(row) = selected else {
        return Err(AzothError::invalid_input(
            "demand",
            format!(
                "No gas turbine covers {:.6} W at redundancy factor {redundancy_factor}",
                demand.value
            ),
        ));
    };

    let power_w = rated_power_w(row);
    Ok(GasTurbineBestFitResult {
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
