//! `eos.ph_flash_single_comp` - NeqSim's `PHflashSingleComp`.
//!
//! Spec: `specs/models/eos/ph_flash_single_comp.toml`. A pure component at a pressure has
//! a saturation temperature rather than a flash: below the critical pressure the enthalpy
//! between the saturated liquid's and the vapour's is a lever-rule split at that
//! temperature. Outside the span - and above the critical pressure, where there is no
//! saturation line - the class falls back to the general PH inversion, which is this
//! model's [`crate::flash_property::solve_temperature`] call.

use azoth_core::units::{MolarEnergy, Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::algorithm_of;
use crate::flash_property::{Property, solve_temperature};
use crate::mixture::Mixture;
use crate::model_gen;
use crate::molar_enthalpy_entropy::{IdealGasModel, molar_enthalpy_entropy};
use crate::pure_saturation_temperature::{pure_saturation_temperature, saturated_root_states};
use crate::results::{PhFlashSingleCompResult, Phase};

/// The temperature and split of a pure component at a pressure and molar enthalpy.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture is not one component.
/// * [`AzothError::OutOfRange`] if `P` is not positive, or the general inversion cannot
///   be evaluated.
/// * [`AzothError::SolverNotConverged`] if either the saturation temperature or the
///   general inversion reaches its cap.
#[allow(non_snake_case)] // `P` is the symbol in the chemistry
pub fn ph_flash_single_comp(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    p: Pressure,
    h: MolarEnergy,
) -> Result<PhFlashSingleCompResult> {
    let spec = &model_gen::PH_FLASH_SINGLE_COMP_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(p.value),
            "H" => Some(h.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if mixture.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure component's PH state needs one component and this mixture has {}. \
                 A mixture's pressure-enthalpy state is `eos.ph_flash`",
                mixture.len()
            ),
        ));
    }
    let algorithm = algorithm_of(spec)?;
    let component = &mixture.components()[0];

    if p.value < component.pc.value {
        let saturation = pure_saturation_temperature(mixture, p, algorithm)?;
        let (liquid, vapour) = saturated_root_states(mixture, kelvins(saturation), p)?;
        let x = [1.0];
        let h_liq =
            molar_enthalpy_entropy(mixture, ideal_gas, kelvins(saturation), p, &x, liquid.z)?
                .h
                .value;
        let h_gas =
            molar_enthalpy_entropy(mixture, ideal_gas, kelvins(saturation), p, &x, vapour.z)?
                .h
                .value;
        let span = h_gas - h_liq;
        if span > 0.0 && h.value >= h_liq && h.value <= h_gas {
            return Ok(PhFlashSingleCompResult {
                temperature: kelvins(saturation),
                vapour_fraction: Some((h.value - h_liq) / span),
                phase: Phase::TwoPhase,
                iterations: 0,
                residual: 0.0,
                warnings,
            });
        }
    }

    // The class's `PHflash2(Hspec, 0)` fallback: the general inversion at the same
    // pressure, from the temperature the spec declares.
    let solution = solve_temperature(
        mixture,
        ideal_gas,
        p,
        h.value,
        &[1.0],
        Property::Enthalpy,
        algorithm,
    )?;
    warnings.extend(solution.warnings);
    Ok(PhFlashSingleCompResult {
        temperature: kelvins(solution.temperature),
        vapour_fraction: solution.flash.vapour_fraction,
        phase: solution.flash.phase,
        iterations: solution.iterations,
        residual: solution.residual,
        warnings,
    })
}
