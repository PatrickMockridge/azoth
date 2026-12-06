//! `eos.parahydrogen_conductivity_factor` - the bounded conductivity correction.
//!
//! Spec: `specs/calcs/eos/parahydrogen_conductivity_factor.toml`.

use azoth_core::units::ThermodynamicTemperature;
use azoth_core::{AzothError, Result, apply_checks};

use crate::hydrogen_rotational::{conductivity_factor, equilibrium_para_fraction};
use crate::results::ParahydrogenConductivityFactorResult;
use crate::spec_gen;

/// The multiplier for normal-hydrogen thermal conductivity.
///
/// # Errors
/// * [`azoth_core::AzothError::OutOfRange`] on a non-positive temperature, or on a
///   supplied para fraction that is not finite and in `[0, 1]`.
pub fn parahydrogen_conductivity_factor(
    t: ThermodynamicTemperature,
    para_fraction: Option<f64>,
) -> Result<ParahydrogenConductivityFactorResult> {
    let spec = &spec_gen::PARAHYDROGEN_CONDUCTIVITY_FACTOR_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let fraction = match para_fraction {
        Some(value) => {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(AzothError::out_of_range(
                    "para_fraction",
                    value,
                    "a para fraction must be finite and in the range [0, 1]",
                ));
            }
            value
        }
        None => equilibrium_para_fraction(t.value),
    };

    Ok(ParahydrogenConductivityFactorResult {
        factor: conductivity_factor(t.value, fraction),
        warnings,
    })
}
