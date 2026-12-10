//! `eos.solid_fugacity` - a pure solid's fugacity coefficient, from tabulated properties.
//!
//! ```text
//! phi_solid = phi_liq(T, P) exp( -dH_fus/(R T) (1 - T/T_tp)
//!                              + dCp_SL/(R T) (T_tp - T)
//!                              - dCp_SL/R ln(T_tp/T)
//!                              - dV_sl (P_bar - 1)/(R T) )
//! ```
//!
//! Spec: `specs/calcs/eos/solid_fugacity.toml`, which carries the three input routes for the
//! heat-capacity difference and the measurement that pins the whole expression.
//!
//! NeqSim's `ComponentSolid.fugcoef2`. **The reference is a *liquid*** - `fugcoef2`
//! initialises it `PhaseType.LIQUID`, where the class's other entry (`fugcoef`) uses a gas at
//! the component's solid vapour pressure and is a different model - and it is the host's own
//! class, so `eos` is an input and not a label.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, apply_checks};

use crate::Alpha;
use crate::Cubic;
use crate::mixture::{Component, Mixture, RootSide};
use crate::results::SolidFugacityResult;
use crate::spec_gen;

/// NeqSim's `R`, which `Component` states as a literal.
pub const R: f64 = 8.314_462_1;

/// One atmosphere in bar: the pressure the volume term is referred to in NeqSim's own code.
const REFERENCE_PRESSURE_BAR: f64 = 1.0;

/// Water's triple-point temperature, IAPWS R14-08(2011), K.
const WATER_TRIPLE_TEMPERATURE: f64 = 273.16;

/// Water's triple-point pressure, IAPWS R14-08(2011), Pa.
const WATER_TRIPLE_PRESSURE: f64 = 611.657;

/// The solid-liquid heat-capacity difference NeqSim overrides for water, J/(mol K).
const WATER_DELTA_CP: f64 = 37.12;

/// Ice-Ih's melting-pressure slope at the triple point, Pa/K, IAPWS R14-08(2011) eq. 1.
const WATER_MELTING_PRESSURE_SLOPE: f64 = -(WATER_TRIPLE_PRESSURE / WATER_TRIPLE_TEMPERATURE)
    * (1195393.37 * 3.0 + 80818.3159 * 25.75 + 3338.26860 * 103.75);

/// A pure solid's fugacity coefficient at a state.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `eos` is not a cubic this reaches.
/// * [`AzothError::OutOfRange`] if any of the constants or the state is not positive.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub fn solid_fugacity(
    heat_of_fusion: f64,
    triple_point_temperature: f64,
    delta_cp_sl: f64,
    delta_solid_volume: f64,
    tc: ThermodynamicTemperature,
    pc: Pressure,
    omega: f64,
    T: ThermodynamicTemperature,
    P: Pressure,
    eos: &str,
) -> Result<SolidFugacityResult> {
    let spec = &spec_gen::SOLID_FUGACITY_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "heat_of_fusion" => Some(heat_of_fusion),
            "triple_point_temperature" => Some(triple_point_temperature),
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let cubic = match eos {
        "pr" => Cubic::Pr,
        "srk" => Cubic::Srk,
        other => {
            return Err(AzothError::invalid_input(
                "eos",
                format!(
                    "`{other}` is not a cubic this reaches: NeqSim builds the reference liquid \
                     from the *host phase's* class, and only `pr` and `srk` are ported"
                ),
            ));
        }
    };

    // **The reference liquid**: this component alone, on the fluid's own cubic, on the liquid
    // root.
    let alpha = match cubic {
        Cubic::Pr => Alpha::Pr,
        _ => Alpha::Srk,
    };
    let reference = Mixture::new(vec![Component::new(tc, pc, omega)?], vec![0.0])?
        .with_cubic(cubic)
        .with_alpha(alpha);

    Ok(SolidFugacityResult {
        fugacity_coefficient: solid_fugacity_on(
            &reference,
            heat_of_fusion,
            triple_point_temperature,
            delta_cp_sl,
            delta_solid_volume,
            T,
            P,
            false,
        )?,
        warnings,
    })
}

/// NeqSim's `ComponentSolid.fugcoef2` on a caller's reference phase.
///
/// **The reference is an input, not a critical-constant reconstruction**, because the class
/// builds it from the host phase's own class: for a Statoil-CPA fluid the pure liquid is water
/// under the CPA attraction and association, not a plain cubic reading of `Tc`, `Pc` and
/// `omega`. The public id keeps its plain-cubic reference; the tabulated solid route passes
/// the host's.
///
/// **`water` selects the class's override**, which is a different arithmetic and not a
/// parameter choice: the triple point is `273.16 K` / `611.657 Pa`, the heat-capacity
/// difference is the hardcoded `37.12`, and the fusion volume is the IAPWS Clapeyron slope
/// rather than the caller's `delta_solid_volume` (water's solid density column is zero
/// upstream). The caller's `delta_cp_sl` and `delta_solid_volume` are ignored on that branch.
#[allow(clippy::too_many_arguments, non_snake_case)]
pub(crate) fn solid_fugacity_on(
    reference: &Mixture,
    heat_of_fusion: f64,
    triple_point_temperature: f64,
    delta_cp_sl: f64,
    delta_solid_volume: f64,
    T: ThermodynamicTemperature,
    P: Pressure,
    water: bool,
) -> Result<f64> {
    let reduced = reference.reduced_parameters(T, P)?;
    let state = reference.phase_state(&reduced, &[1.0], RootSide::Liquid)?;
    let phi_liquid = state.ln_phi[0].exp();

    let exponent = if water {
        let fusion_volume =
            -heat_of_fusion / (WATER_TRIPLE_TEMPERATURE * WATER_MELTING_PRESSURE_SLOPE);
        let pressure_correction = fusion_volume * (P.value - WATER_TRIPLE_PRESSURE) / (R * T.value);
        -heat_of_fusion / (R * T.value) * (1.0 - T.value / WATER_TRIPLE_TEMPERATURE)
            + WATER_DELTA_CP / (R * T.value) * (WATER_TRIPLE_TEMPERATURE - T.value)
            - WATER_DELTA_CP / R * (WATER_TRIPLE_TEMPERATURE / T.value).ln()
            + pressure_correction
    } else {
        let pressure_bar = P.value / 1.0e5;
        -heat_of_fusion / (R * T.value) * (1.0 - T.value / triple_point_temperature)
            + delta_cp_sl / (R * T.value) * (triple_point_temperature - T.value)
            - delta_cp_sl / R * (triple_point_temperature / T.value).ln()
            - delta_solid_volume * (pressure_bar - REFERENCE_PRESSURE_BAR) / (R * T.value)
    };

    Ok(phi_liquid * exponent.exp())
}
