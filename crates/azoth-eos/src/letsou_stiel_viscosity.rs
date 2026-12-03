//! `eos.letsou_stiel_viscosity` - the Letsou-Stiel saturated-liquid viscosity.

use azoth_core::units::{MolarMass, Pressure, ThermodynamicTemperature, pascal_seconds};
use azoth_core::{AzothError, Result, apply_checks};

use crate::results::LetsouStielViscosityResult;
use crate::spec_gen;

/// The class's accepted phase kinds; a gas is refused.
fn is_liquid_phase(phase_type: &str) -> Result<()> {
    match phase_type {
        "oil" | "aqueous" | "liquid" => Ok(()),
        "gas" => Err(AzothError::invalid_input(
            "phase_type",
            "Letsou-Stiel requires a liquid phase",
        )),
        other => Err(AzothError::invalid_input(
            "phase_type",
            format!("`{other}` is not one of gas, oil, aqueous or liquid"),
        )),
    }
}

/// The saturated-liquid viscosity of a pure component.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the phase is a gas, if `T/Tc` is outside
///   `[0.76, 0.98]`, or if a parameter is not positive.
#[allow(non_snake_case)] // `T`, `Tc` and `Pc` are the published symbols
pub fn letsou_stiel_viscosity(
    molar_mass: MolarMass,
    tc: ThermodynamicTemperature,
    pc: Pressure,
    omega: f64,
    T: ThermodynamicTemperature,
    phase_type: &str,
) -> Result<LetsouStielViscosityResult> {
    let spec = &spec_gen::LETSOU_STIEL_VISCOSITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "tc" => Some(tc.value),
            "pc" => Some(pc.value),
            _ => None,
        },
        &mut warnings,
    )?;
    is_liquid_phase(phase_type)?;
    if !molar_mass.value.is_finite() || molar_mass.value <= 0.0 {
        return Err(AzothError::invalid_input(
            "molar_mass",
            "Letsou-Stiel requires a finite positive molar mass",
        ));
    }
    if !omega.is_finite() {
        return Err(AzothError::invalid_input(
            "omega",
            "Letsou-Stiel requires a finite acentric factor",
        ));
    }
    let tr = T.value / tc.value;
    if !(0.76..=0.98).contains(&tr) {
        return Err(AzothError::invalid_input(
            "T",
            format!("Letsou-Stiel requires 0.76 <= T/Tc <= 0.98, got T/Tc = {tr}"),
        ));
    }
    let xi0 = (1.5174 - tr * (2.135 - 0.75 * tr)) * 1.0e-5;
    let xi1 = (4.2552 - tr * (7.674 - 3.4 * tr)) * 1.0e-5;
    let xi = 2173.424 * tc.value.powf(1.0 / 6.0)
        / ((molar_mass.value * 1000.0).sqrt() * pc.value.powf(2.0 / 3.0));
    let mu = (xi0 + omega * xi1) / xi;
    if !mu.is_finite() || mu <= 0.0 {
        return Err(AzothError::invalid_input(
            "molar_mass",
            "Letsou-Stiel parameters produce a nonpositive or nonfinite viscosity",
        ));
    }
    Ok(LetsouStielViscosityResult {
        mu: pascal_seconds(mu),
        warnings,
    })
}
