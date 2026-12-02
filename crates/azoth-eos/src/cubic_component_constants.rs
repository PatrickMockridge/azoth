//! `eos.cubic_component_constants` - Redlich-Kwong's and SRK's `a` and `b`.
//!
//! Spec: `specs/calcs/eos/cubic_component_constants.toml`. `ComponentSrk` and
//! `ComponentRK` state the same Omega pair; the difference between the two classes is
//! the alpha, not `a` or `b`.

use azoth_core::units::{Pressure, ThermodynamicTemperature, cubic_meters_per_mole};
use azoth_core::{AzothError, Result, Warning, apply_checks};

use crate::association::R;
use crate::results::CubicComponentConstantsResult;
use crate::spec_gen;

/// Redlich-Kwong's attraction coefficient `1/(9 (2**(1/3) - 1))`.
fn omega_a() -> f64 {
    1.0 / (9.0 * (2.0_f64.powf(1.0 / 3.0) - 1.0))
}

/// Redlich-Kwong's covolume coefficient `(2**(1/3) - 1)/3`.
fn omega_b() -> f64 {
    (2.0_f64.powf(1.0 / 3.0) - 1.0) / 3.0
}

/// The dimensional `a` and `b` of a Redlich-Kwong or SRK component.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `cubic` is neither `"srk"` nor `"rk"`.
/// * [`AzothError::OutOfRange`] if `tc` or `pc` is not positive.
#[allow(non_snake_case)] // `tc` and `pc` are the symbols in the equation
pub fn cubic_component_constants(
    tc: ThermodynamicTemperature,
    pc: Pressure,
    cubic: &str,
) -> Result<CubicComponentConstantsResult> {
    let spec = &spec_gen::CUBIC_COMPONENT_CONSTANTS_SPEC;
    let mut warnings: Vec<Warning> = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "tc" => Some(tc.value),
            "pc" => Some(pc.value),
            _ => None,
        },
        &mut warnings,
    )?;
    match cubic {
        "srk" | "rk" => {}
        other => {
            return Err(AzothError::invalid_input(
                "cubic",
                format!(
                    "{other:?} is not a cubic this calculation states; it is \"srk\" or \"rk\""
                ),
            ));
        }
    }

    let a = omega_a() * R * R * tc.value * tc.value / pc.value;
    let b = omega_b() * R * tc.value / pc.value;
    Ok(CubicComponentConstantsResult {
        a,
        b: cubic_meters_per_mole(b),
        warnings,
    })
}
