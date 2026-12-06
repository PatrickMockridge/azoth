//! `eos.bet_adsorption` - the BET multilayer isotherm over the adsorption parameter table.
//!
//! Spec: `specs/calcs/eos/bet_adsorption.toml`.

use azoth_core::units::{MolarMass, Pressure, ThermodynamicTemperature, moles_per_kilogram};
use azoth_core::{AzothError, Result, apply_checks};

use crate::adsorption_parameters::lookup;
use crate::results::BetAdsorptionResult;
use crate::spec_gen;

/// `BETAdsorption`'s `maxLayers = Integer.MAX_VALUE`.
const MAX_LAYERS: f64 = 2_147_483_647.0;
/// `BETAdsorption.setDefaultParameters`'s `cBET[comp] = 100.0`.
const DEFAULT_C: f64 = 100.0;
/// `AbstractAdsorptionModel`'s `betSurfaceArea = 1000.0` m2/g.
const DEFAULT_SURFACE_AREA: f64 = 1000.0;
/// `BETAdsorption.setDefaultParameters`'s `molarMass * 0.162`.
const MONOLAYER_FACTOR: f64 = 0.162;

/// One component's BET surface excess on a solid.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a negative partial pressure, a non-positive
///   temperature or saturation pressure, or a non-finite input the range engine refuses.
/// * [`AzothError::InvalidInput`] on a non-integral layer count, a missing molar mass on
///   the default path, or a non-finite result.
pub fn bet_adsorption(
    component: &str,
    solid: Option<&str>,
    partial_pressure: Pressure,
    t: ThermodynamicTemperature,
    saturation_pressure: Pressure,
    max_layers: Option<f64>,
    molar_mass: Option<MolarMass>,
) -> Result<BetAdsorptionResult> {
    let solid = solid.unwrap_or("AC");
    let spec = &spec_gen::BET_ADSORPTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "partial_pressure" => Some(partial_pressure.value),
            "T" => Some(t.value),
            "saturation_pressure" => Some(saturation_pressure.value),
            "molar_mass" => molar_mass.map(|value| value.value),
            _ => None,
        },
        &mut warnings,
    )?;

    if !partial_pressure.value.is_finite() || !t.value.is_finite() {
        return Err(AzothError::invalid_input(
            "partial_pressure",
            "the class requires finite pressure and temperature",
        ));
    }
    if !saturation_pressure.value.is_finite() {
        return Err(AzothError::invalid_input(
            "saturation_pressure",
            "the relative pressure divides by a finite saturation pressure",
        ));
    }
    let layers = match max_layers {
        Some(value) if !value.is_finite() || value.fract() != 0.0 => {
            return Err(AzothError::invalid_input(
                "max_layers",
                "the class's maxLayers is an int; a non-integral value is not one",
            ));
        }
        Some(value) => value,
        None => MAX_LAYERS,
    };

    let pressure_bar = partial_pressure.value / 1.0e5;
    let saturation_bar = saturation_pressure.value / 1.0e5;
    let x = pressure_bar / saturation_bar;

    let (q_monolayer, c, parameters_found) = match lookup(component, solid) {
        Some(row) => (row.qmax, row.c_bet, true),
        None => {
            let Some(molar_mass) = molar_mass else {
                return Err(AzothError::invalid_input(
                    "molar_mass",
                    "the class's default monolayer capacity reads the component's molar mass",
                ));
            };
            (
                DEFAULT_SURFACE_AREA * 1.0e-3 / (molar_mass.value * MONOLAYER_FACTOR),
                DEFAULT_C,
                false,
            )
        }
    };

    let surface_excess = if x >= 1.0 {
        q_monolayer * layers
    } else if x <= 0.0 {
        0.0
    } else if layers < MAX_LAYERS {
        let xn = x.powf(layers);
        let xn1 = x.powf(layers + 1.0);
        let numerator = q_monolayer * c * x * (1.0 - (layers + 1.0) * xn + layers * xn1);
        let denominator = (1.0 - x) * (1.0 + (c - 1.0) * x - c * xn1);
        let value = numerator / denominator;
        if value < 0.0 { 0.0 } else { value }
    } else {
        let numerator = q_monolayer * c * x;
        let denominator = (1.0 - x) * (1.0 - x + c * x);
        let value = numerator / denominator;
        if value < 0.0 { 0.0 } else { value }
    };
    let number_of_layers = if q_monolayer < 1.0e-20 {
        0.0
    } else {
        surface_excess / q_monolayer
    };

    if !surface_excess.is_finite() || !number_of_layers.is_finite() {
        return Err(AzothError::invalid_input(
            "saturation_pressure",
            "the isotherm produced a non-finite surface excess",
        ));
    }

    Ok(BetAdsorptionResult {
        surface_excess: moles_per_kilogram(surface_excess),
        number_of_layers,
        q_monolayer: moles_per_kilogram(q_monolayer),
        c_bet: c,
        relative_pressure: x,
        parameters_found,
        warnings,
    })
}
