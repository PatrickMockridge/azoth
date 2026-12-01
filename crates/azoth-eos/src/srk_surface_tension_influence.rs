//! `eos.srk_surface_tension_influence` - `ComponentSrk`'s influence parameter.
//!
//! Spec: `specs/calcs/eos/srk_surface_tension_influence.toml`. The value is in
//! NeqSim's own unit; the class states no dimension and this library does not invent
//! one. The five coefficients and the `6.023e23` Avogadro number are the class's.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{AzothError, Result, Warning, apply_checks};

use crate::association::R;
use crate::results::SrkSurfaceTensionInfluenceResult;
use crate::spec_gen;

const INFLUENCE: [f64; 5] = [
    -0.7708158524,
    0.4990571549,
    0.8645478315,
    -0.3509810630,
    -0.1611763157,
];
const AVOGADRO: f64 = 6.023e23;

/// The gradient-theory influence parameter `ComponentSrk` derives for a component.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `component_role` is not one of the five spellings.
/// * [`AzothError::OutOfRange`] if `tc`, `pc` or `T` is not positive.
#[allow(non_snake_case)] // `T` is the symbol in the chemistry
pub fn srk_surface_tension_influence(
    tc: ThermodynamicTemperature,
    pc: Pressure,
    omega: f64,
    T: ThermodynamicTemperature,
    component_role: &str,
) -> Result<SrkSurfaceTensionInfluenceResult> {
    let spec = &spec_gen::SRK_SURFACE_TENSION_INFLUENCE_SPEC;
    let mut warnings: Vec<Warning> = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "tc" => Some(tc.value),
            "pc" => Some(pc.value),
            "T" => Some(T.value),
            _ => None,
        },
        &mut warnings,
    )?;

    match component_role {
        "default" | "co2" | "water" | "meg" | "teg" => {}
        other => {
            return Err(AzothError::invalid_input(
                "component_role",
                format!(
                    "{other:?} is not a role this calculation has; it is \"default\", \
                     \"co2\", \"water\", \"meg\" or \"teg\""
                ),
            ));
        }
    }

    // The class's name rules are checked before the arithmetic.
    if component_role == "water" {
        return Ok(SrkSurfaceTensionInfluenceResult {
            influence_parameter: 1.9939776242117276e-20,
            warnings,
        });
    }
    if component_role == "meg" {
        return Ok(SrkSurfaceTensionInfluenceResult {
            influence_parameter: 9.784248343727627e-20,
            warnings,
        });
    }
    if component_role == "teg" {
        return Ok(SrkSurfaceTensionInfluenceResult {
            influence_parameter: 9.01662233371129e-19,
            warnings,
        });
    }

    let omega_a = 1.0 / (9.0 * (2.0_f64.powf(1.0 / 3.0) - 1.0));
    let omega_b = (2.0_f64.powf(1.0 / 3.0) - 1.0) / 3.0;
    let a = omega_a * R * R * tc.value * tc.value / pc.value;
    let b = omega_b * R * tc.value / pc.value;
    let m = 0.48 + 1.574 * omega - 0.176 * omega * omega;
    let alpha = (1.0 + m * (1.0 - (T.value / tc.value).sqrt())).powi(2);
    let a_t = a * alpha;

    let mut tr = 1.0 - T.value / tc.value;
    if tr < 0.0 {
        tr = if component_role == "co2" { 0.1 } else { 0.6 };
    }
    let aa = INFLUENCE[0] + INFLUENCE[1] * omega;
    let bb = INFLUENCE[2] + INFLUENCE[3] * omega + INFLUENCE[4] * omega * omega;
    let influence = a_t * (b.powf(2.0 / 3.0)) * (aa * tr + bb) / AVOGADRO.powf(2.0 / 3.0);

    Ok(SrkSurfaceTensionInfluenceResult {
        influence_parameter: influence,
        warnings,
    })
}
