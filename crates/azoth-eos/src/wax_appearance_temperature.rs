//! `eos.wax_appearance_temperature` - the WAT from a bracket of independent flashes.
//!
//! Spec: `specs/models/eos/wax_appearance_temperature.toml`. Oracle:
//! `validation/neqsim/captures/wax_row_probe.tsv`.
//!
//! NeqSim's `WATcalc`: the onset is the transition through a wax mass fraction of `1e-8`,
//! found by a ten-kelvin walk from the feed's temperature and bisected to `1e-4` K. Every
//! trial starts from the feed, so an existing wax phase cannot seed a spurious answer. The
//! returned temperature is the warm endpoint of the final bracket, where the wax is absent.

use azoth_core::units::{Pressure, ThermodynamicTemperature, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::mixture::Mixture;
use crate::model_gen;
use crate::results::WaxAppearanceTemperatureResult;

/// The numerical wax appearance threshold, mass fraction of the whole fluid.
const WAX_MASS_TOLERANCE: f64 = 1.0e-8;
/// The final bracket's maximum width, in K.
const TEMPERATURE_TOLERANCE: f64 = 1.0e-4;
/// The search bounds and step, the class's own numerical guards.
const MIN_TEMPERATURE: f64 = 100.0;
const MAX_TEMPERATURE: f64 = 1000.0;
const SEARCH_STEP: f64 = 10.0;
/// The cap on all trial flashes, endpoint verification included.
const MAX_FLASHES: u32 = 120;

/// The wax appearance temperature of a feed at a pressure.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if `z` is not a composition, a nonzero wax former is
///   absent, the `wax_model` is not one of the four names, or the search cannot find a
///   reproducible bracket in 100-1000 K.
/// * [`AzothError::OutOfRange`] if `T_start` is outside 100-1000 K or `P` is not positive.
#[allow(non_snake_case)] // `T_start` and `P` are the spec's symbols
pub fn wax_appearance_temperature(
    mixture: &Mixture,
    T_start: ThermodynamicTemperature,
    P: Pressure,
    z: &[f64],
    wax_model: &str,
) -> Result<WaxAppearanceTemperatureResult> {
    let spec = &model_gen::WAX_APPEARANCE_TEMPERATURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T_start" => Some(T_start.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if z.len() != mixture.len() {
        return Err(AzothError::invalid_input(
            "z",
            format!(
                "a feed for {} components has {} entries",
                mixture.len(),
                z.len()
            ),
        ));
    }
    if !mixture
        .components()
        .iter()
        .zip(z)
        .any(|(component, fraction)| component.wax_former && *fraction > 0.0)
    {
        return Err(AzothError::invalid_input(
            "components",
            "calcWAT requires at least one nonzero wax-forming component",
        ));
    }

    let mut evaluations = 0u32;
    let has_wax = |temperature: f64, evaluations: &mut u32| -> Result<bool> {
        *evaluations += 1;
        if *evaluations > MAX_FLASHES {
            return Err(AzothError::invalid_input(
                "T_start",
                format!("the wax appearance search exceeded {MAX_FLASHES} flashes"),
            ));
        }
        let result = crate::tp_multiflash_wax(mixture, kelvins(temperature), P, z, wax_model)?;
        Ok(crate::wax_model::wax_mass_fraction(mixture, &result)? > WAX_MASS_TOLERANCE)
    };

    let mut temperature = T_start.value;
    let mut lower = f64::NAN;
    let mut upper = f64::NAN;
    let present = has_wax(temperature, &mut evaluations)?;
    if present {
        lower = temperature;
        let mut wax = present;
        while wax && temperature < MAX_TEMPERATURE {
            temperature = (temperature + SEARCH_STEP).min(MAX_TEMPERATURE);
            wax = has_wax(temperature, &mut evaluations)?;
            if wax {
                lower = temperature;
            } else {
                upper = temperature;
            }
        }
    } else {
        upper = temperature;
        let mut wax = present;
        while !wax && temperature > MIN_TEMPERATURE {
            temperature = (temperature - SEARCH_STEP).max(MIN_TEMPERATURE);
            wax = has_wax(temperature, &mut evaluations)?;
            if wax {
                lower = temperature;
            } else {
                upper = temperature;
            }
        }
    }
    if !lower.is_finite() || !upper.is_finite() {
        return Err(AzothError::invalid_input(
            "T_start",
            "no wax appearance bracket in the 100-1000 K search range",
        ));
    }
    while upper - lower > TEMPERATURE_TOLERANCE {
        let middle = 0.5 * (lower + upper);
        if has_wax(middle, &mut evaluations)? {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    // Both sides are re-evaluated independently; a bracket that does not reproduce is refused
    // rather than published as an incipient phase.
    if !has_wax(lower, &mut evaluations)? || has_wax(upper, &mut evaluations)? {
        return Err(AzothError::invalid_input(
            "T_start",
            "the wax appearance endpoints were not reproducible",
        ));
    }

    Ok(WaxAppearanceTemperatureResult {
        wax_temperature: kelvins(upper),
        bracket_lower: kelvins(lower),
        bracket_upper: kelvins(upper),
        flash_evaluations: evaluations,
        warnings,
    })
}
