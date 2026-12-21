//! The reactive PS flash as a model: `reactions.reactive_ps_flash`.
//!
//! The class is `ReactiveMultiphasePHflash` with `setEntropySpec`; the outer loop is
//! [`crate::ph_flash_loop::solve_entropy_spec`], and its inner step is the reactive TP flash.
//! A reactionless, non-ionic fluid with a possible vapour-liquid split delegates to
//! `azoth_eos::ps_flash`, as the class delegates to NeqSim's `PSFlash`.

use azoth_core::units::{joules_per_mole_kelvin, pascals};
use azoth_core::warning::Warning;
use azoth_core::{AzothError, CalcResult, Result, apply_checks};
use azoth_eos::Cubic;
use azoth_eos::databank::mixture_of;

use crate::databank::{formation_properties, ionic_charge};
use crate::formula_matrix::FormulaMatrix;
use crate::model_gen;
use crate::ph_flash_loop::{PsState, solve_entropy_spec};
use crate::reactive_ph_flash::state_thermo;
use crate::reactive_tp_flash::reactive_tp_flash;

/// The cubic this model flashes with when the caller states none.
pub const DEFAULT_CUBIC: Cubic = Cubic::Srk;

/// What the reactive PS flash answers with.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactivePsFlashResult {
    /// The temperature the loop stopped at.
    pub temperature: f64,
    /// `isConverged`. Also true where the bracket closed rather than the residual.
    pub converged: bool,
    /// `getOuterIterations`: the temperature steps taken.
    pub outer_iterations: u32,
    /// `getTotalInnerIterations`: every inner flash's passes, summed.
    pub total_inner_iterations: u32,
    /// Caveats: the spec's skipped input bounds.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReactivePsFlashResult {
    const CALC_ID: &'static str = "reactions.reactive_ps_flash";
    const FIELDS: &'static [&'static str] = &[
        "temperature",
        "converged",
        "outer_iterations",
        "total_inner_iterations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// `reactions.reactive_ps_flash`: the temperature at which a reactive fluid's entropy matches
/// a specification, at fixed pressure.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a shape disagreement or a component the databank does not
/// carry; whatever the inner flash and the entropy state raise.
#[allow(clippy::too_many_arguments)]
pub fn reactive_ps_flash(
    components: &[String],
    cubic: Cubic,
    initial_temperature: f64,
    pressure: f64,
    moles: &[f64],
    entropy: f64,
    max_phases: usize,
) -> Result<ReactivePsFlashResult> {
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::REACTIVE_PS_FLASH_SPEC.input_checks(),
        |quantity| match quantity {
            "T" => Some(initial_temperature),
            "P" => Some(pressure),
            "max_phases" => Some(max_phases as f64),
            _ => None,
        },
        &mut warnings,
    )?;

    if components.len() != moles.len() {
        return Err(AzothError::InvalidInput {
            field: "moles".to_string(),
            reason: format!(
                "{} entry(ies) against {} component(s)",
                moles.len(),
                components.len()
            ),
        });
    }
    let names: Vec<&str> = components.iter().map(String::as_str).collect();
    let (mixture, ideal) = mixture_of(&names, cubic, None)?;

    let mut formation = Vec::with_capacity(components.len());
    for component in components {
        let properties =
            formation_properties(component)?.ok_or_else(|| AzothError::InvalidInput {
                field: "components".to_string(),
                reason: format!(
                    "the component databank carries no formation row for `{component}`"
                ),
            })?;
        formation.push(properties.enthalpy_of_formation);
    }

    let mut has_ions = false;
    for component in components {
        match ionic_charge(component)? {
            Some(charge) if charge != 0.0 => has_ions = true,
            Some(_) => {}
            None => {
                return Err(AzothError::InvalidInput {
                    field: "components".to_string(),
                    reason: format!("the component databank has no row for `{component}`"),
                });
            }
        }
    }

    let total_moles: f64 = moles.iter().sum();
    if total_moles <= 0.0 {
        return Err(AzothError::InvalidInput {
            field: "moles".to_string(),
            reason: "the feed holds no moles".to_string(),
        });
    }

    let matrix = FormulaMatrix::build(components)?;
    let could_have_vle = mixture
        .components()
        .iter()
        .any(|component| component.tc.value > initial_temperature);
    if matrix.independent_reactions() == 0 && !has_ions && could_have_vle {
        let composition: Vec<f64> = moles.iter().map(|n| n / total_moles).collect();
        let molar = entropy / total_moles;
        let flashed = azoth_eos::ps_flash::ps_flash(
            &mixture,
            &ideal,
            pascals(pressure),
            joules_per_mole_kelvin(molar),
            &composition,
        )?;
        return Ok(ReactivePsFlashResult {
            temperature: flashed.temperature.value,
            converged: true,
            outer_iterations: 1,
            total_inner_iterations: 0,
            warnings,
        });
    }

    let components = components.to_vec();
    let moles = moles.to_vec();
    let mut inner = |temperature: f64| -> Result<PsState> {
        let outcome = reactive_tp_flash(
            &components,
            cubic,
            temperature,
            pressure,
            &moles,
            max_phases,
        )?;
        let (_enthalpy, entropy, cp) = state_thermo(
            &mixture,
            &ideal,
            &outcome,
            temperature,
            pressure,
            &formation,
        )?;
        Ok(PsState {
            iterations: outcome.total_iterations,
            entropy,
            cp,
        })
    };

    let outcome = solve_entropy_spec(initial_temperature, entropy, &mut inner)?;
    Ok(ReactivePsFlashResult {
        temperature: outcome.temperature,
        converged: outcome.converged,
        outer_iterations: outcome.outer_iterations,
        total_inner_iterations: outcome.total_inner_iterations,
        warnings,
    })
}
