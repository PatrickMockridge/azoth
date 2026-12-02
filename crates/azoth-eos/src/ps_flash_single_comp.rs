//! `eos.ps_flash_single_comp` - NeqSim's `PSflashSingleComp`.
//!
//! Spec: `specs/models/eos/ps_flash_single_comp.toml`. The entropy counterpart of
//! [`crate::ph_flash_single_comp`]: below the critical pressure the entropy between the
//! saturated liquid's and the vapour's is a lever-rule split at the saturation
//! temperature; outside the span, and above the critical pressure, the general PS
//! inversion answers. The class also resets each phase's composition to one and applies
//! `PSFlash`'s input and result postconditions; a pure state is one at every composition,
//! and the postconditions are the finite `P`/`S` checks and a [`crate::results::Phase`]
//! with a fraction in `[0, 1]`.

use azoth_core::units::{MolarHeatCapacity, Pressure, kelvins};
use azoth_core::{AzothError, Result, apply_checks};

use crate::algorithm_of;
use crate::flash_property::{Property, solve_temperature};
use crate::mixture::Mixture;
use crate::model_gen;
use crate::molar_enthalpy_entropy::{IdealGasModel, molar_enthalpy_entropy};
use crate::pure_saturation_temperature::{pure_saturation_temperature, saturated_root_states};
use crate::results::{Phase, PsFlashSingleCompResult};

/// The temperature and split of a pure component at a pressure and molar entropy.
///
/// # Errors
/// * [`AzothError::InvalidInput`] if the mixture is not one component, or `S` is not finite.
/// * [`AzothError::OutOfRange`] if `P` is not positive, or the general inversion cannot be
///   evaluated.
/// * [`AzothError::SolverNotConverged`] if either the saturation temperature or the general
///   inversion reaches its cap.
#[allow(non_snake_case)] // `P` and `S` are the symbols in the chemistry
pub fn ps_flash_single_comp(
    mixture: &Mixture,
    ideal_gas: &IdealGasModel,
    p: Pressure,
    s: MolarHeatCapacity,
) -> Result<PsFlashSingleCompResult> {
    let spec = &model_gen::PS_FLASH_SINGLE_COMP_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "P" => Some(p.value),
            "S" => Some(s.value),
            _ => None,
        },
        &mut warnings,
    )?;
    if !s.value.is_finite() {
        return Err(AzothError::invalid_input(
            "S",
            "the specified entropy must be finite; the class's own `validateInput` refuses \
             a non-finite target",
        ));
    }
    if mixture.len() != 1 {
        return Err(AzothError::invalid_input(
            "components",
            format!(
                "a pure component's PS state needs one component and this mixture has {}. \
                 A mixture's pressure-entropy state is `eos.ps_flash`",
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
        let s_liq =
            molar_enthalpy_entropy(mixture, ideal_gas, kelvins(saturation), p, &x, liquid.z)?
                .s
                .value;
        let s_gas =
            molar_enthalpy_entropy(mixture, ideal_gas, kelvins(saturation), p, &x, vapour.z)?
                .s
                .value;
        let span = s_gas - s_liq;
        if span > 0.0 && s.value >= s_liq && s.value <= s_gas {
            return Ok(PsFlashSingleCompResult {
                temperature: kelvins(saturation),
                vapour_fraction: Some((s.value - s_liq) / span),
                phase: Phase::TwoPhase,
                iterations: 0,
                residual: 0.0,
                warnings,
            });
        }
    }

    // The class's `PSflash2(Sspec)` fallback: the general inversion at the same pressure.
    let solution = solve_temperature(
        mixture,
        ideal_gas,
        p,
        s.value,
        &[1.0],
        Property::Entropy,
        algorithm,
    )?;
    warnings.extend(solution.warnings);
    Ok(PsFlashSingleCompResult {
        temperature: kelvins(solution.temperature),
        vapour_fraction: solution.flash.vapour_fraction,
        phase: solution.flash.phase,
        iterations: solution.iterations,
        residual: solution.residual,
        warnings,
    })
}
