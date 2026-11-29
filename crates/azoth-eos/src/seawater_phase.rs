//! `eos.seawater_phase` - the fixed-salinity bulk seawater utility state.
//!
//! ```text
//! v = g_P, rho = M/v, h = (g - T g_T) M, cp = -T g_TT M
//! w = sqrt(-v^2/(g_PP + g_TP^2/g_TT))
//! ```
//!
//! Spec: `specs/models/eos/seawater_phase.toml`. The surface is the same IF97 plus
//! IAPWS-08 saline Gibbs energy `eos.seawater_properties` exposes; there is no flash,
//! and the class's stored `molarVolume * 1e5` convention is not exposed.

use azoth_core::units::{
    Pressure, ThermodynamicTemperature, cubic_meters_per_mole, joules_per_mole,
    joules_per_mole_kelvin, kilograms_per_cubic_meter, meters_per_second,
};
use azoth_core::{Result, apply_checks};

use crate::iapws_if97;
use crate::model_gen;
use crate::results::SeawaterPhaseResult;
use crate::seawater_properties::gibbs_derivative;

/// NeqSim's molar gas constant, the value its `PhaseWaterIAPWS` stores `Z` with.
const NEQSIM_GAS_CONSTANT: f64 = 8.314_462_1;

/// The class's phase molar mass, the databank's 18.015 g/mol - not the IAPWS-08
/// 18.01528 the saline Gibbs surface is converted with in `eos.seawater_properties`.
const PHASE_MOLAR_MASS: f64 = 0.018_015;

/// The default salinity, the class's 35.16504 g/kg.
const DEFAULT_SALINITY: f64 = 0.035_165_04;

/// The seawater utility state at a temperature, pressure and salinity.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] outside the cooling envelope 273.15-353 K,
///   1e5-1.2e7 Pa and 0-0.12 kg/kg, or for a non-finite input.
///
/// # Example
/// ```
/// use azoth_core::units::{kelvins, pascals};
/// use azoth_eos::seawater_phase;
///
/// let r = seawater_phase(kelvins(278.15), pascals(101_325.0), Some(0.035))?;
/// assert!((r.density.value - 1027.5456828557085).abs() < 1e-9);
/// assert_eq!(r.phase, "aqueous");
/// # Ok::<(), azoth_core::AzothError>(())
/// ```
pub fn seawater_phase(
    t: ThermodynamicTemperature,
    p: Pressure,
    salinity: Option<f64>,
) -> Result<SeawaterPhaseResult> {
    let spec = &model_gen::SEAWATER_PHASE_SPEC;
    let mut warnings = Vec::new();
    let salinity = salinity.unwrap_or(DEFAULT_SALINITY);

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "P" => Some(p.value),
            "salinity" => Some(salinity),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_bara = p.value / 1.0e5;
    let salinity_g_per_kg = salinity * 1000.0;
    let g = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 0, 0);
    let g_t = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 1, 0);
    let g_tt = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 2, 0);
    let g_p = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 0, 1);
    let g_tp = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 1, 1);
    let g_pp = gibbs_derivative(t.value, pressure_bara, salinity_g_per_kg, 0, 2);

    let molar_volume = g_p * PHASE_MOLAR_MASS;
    let density = 1.0 / g_p;
    let enthalpy = (g - t.value * g_t) * PHASE_MOLAR_MASS;
    let heat_capacity = -t.value * g_tt * PHASE_MOLAR_MASS;
    let z_factor = p.value * molar_volume / (NEQSIM_GAS_CONSTANT * t.value);
    let sound_speed = (g_p * g_p / (g_tp * g_tp / g_tt - g_pp)).sqrt();
    let phase = if t.value <= iapws_if97::saturation_temperature(p.value / 1.0e6) || salinity > 0.0
    {
        "aqueous"
    } else {
        "gas"
    };

    Ok(SeawaterPhaseResult {
        density: kilograms_per_cubic_meter(density),
        molar_volume: cubic_meters_per_mole(molar_volume),
        z_factor,
        enthalpy: joules_per_mole(enthalpy),
        heat_capacity: joules_per_mole_kelvin(heat_capacity),
        sound_speed: meters_per_second(sound_speed),
        phase: phase.to_string(),
        salinity,
        warnings,
    })
}
