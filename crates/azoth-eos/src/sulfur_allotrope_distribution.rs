//! `eos.sulfur_allotrope_distribution` - the S2-S8 equilibrium distribution.
//!
//! Ideal-gas Gibbs minimisation subject to one sulfur-atom balance, by the class's
//! 200-step bisection. Spec: `specs/calcs/eos/sulfur_allotrope_distribution.toml`.

use azoth_core::units::{Pressure, ThermodynamicTemperature};
use azoth_core::{Result, apply_checks};

use crate::results::SulfurAllotropeDistributionResult;
use crate::spec_gen;
use crate::sulfur_data::allotrope_distribution;

/// The equilibrium mole fractions of S2-S8 and the mean atom count.
///
/// # Errors
/// * [`AzothError::OutOfRange`] on a non-positive temperature or partial pressure.
pub fn sulfur_allotrope_distribution(
    t: ThermodynamicTemperature,
    sulfur_partial_pressure: Pressure,
) -> Result<SulfurAllotropeDistributionResult> {
    let spec = &spec_gen::SULFUR_ALLOTROPE_DISTRIBUTION_SPEC;
    let mut warnings = Vec::new();

    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(t.value),
            "sulfur_partial_pressure" => Some(sulfur_partial_pressure.value),
            _ => None,
        },
        &mut warnings,
    )?;

    let pressure_bar = sulfur_partial_pressure.value / 1.0e5;
    let (fractions, mean) = allotrope_distribution(t.value, pressure_bar);

    Ok(SulfurAllotropeDistributionResult {
        s2_fraction: fractions[0],
        s3_fraction: fractions[1],
        s4_fraction: fractions[2],
        s5_fraction: fractions[3],
        s6_fraction: fractions[4],
        s7_fraction: fractions[5],
        s8_fraction: fractions[6],
        mean_sulfur_atoms: mean,
        warnings,
    })
}
