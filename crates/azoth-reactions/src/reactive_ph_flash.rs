//! The reactive PH flash as a model: `reactions.reactive_ph_flash`.
//!
//! The class's outer loop is [`crate::ph_flash_loop::solve_enthalpy_spec`], and everything it
//! needs comes from the pieces this crate already carries: [`crate::reactive_tp_flash`] for the
//! inner flash at a trial temperature, and `azoth-eos`' `molar_enthalpy_entropy` for the state's
//! sensible enthalpy and its heat capacity. **SRK and the vapour root on every phase**, for the
//! reason the TP model gives - the oracle's systems are `SystemSrkEos` and NeqSim's reactive
//! phases are all `gas`-typed.
//!
//! # What the specification is, and where the class reads it from
//!
//! NeqSim's process-stream enthalpy is a *sensible* one and excludes the ideal-gas formation
//! enthalpies, which a reactive calculation cannot: the composition moves, so the heat that
//! moving it releases belongs in the balance. The class's constructor therefore takes the
//! caller's sensible enthalpy and adds the inventory `sum_i n_i dHf_i` **at whatever
//! composition the system happens to hold when it is constructed** - and its own test constructs
//! it after a flash, so that is the flashed composition and not the feed.
//!
//! A model has no such system to read. This takes the **thermochemical** specification directly
//! and adds nothing, which makes the caller responsible for the same convention on both sides of
//! the comparison - and makes the number the case pins unambiguous. A caller with a sensible
//! enthalpy adds the inventory at their own composition before calling, which is the class's own
//! arithmetic with the composition stated rather than assumed.

use azoth_core::units::{joules_per_mole, kelvins, pascals};
use azoth_core::warning::Warning;
use azoth_core::{AzothError, CalcResult, Result, apply_checks};
use azoth_eos::databank::mixture_of;
use azoth_eos::{Cubic, IdealGasModel, Mixture, RootSide, molar_enthalpy_entropy};

use crate::databank::{formation_properties, ionic_charge};
use crate::formula_matrix::FormulaMatrix;
use crate::model_gen;
use crate::ph_flash_loop::{PhState, solve_enthalpy_spec};
use crate::reactive_tp_flash::{ReactiveTpFlashResult, reactive_tp_flash};

/// The cubic this model flashes with **when the caller states none**, from the oracle's
/// `SystemSrkEos`. It is the default at the boundary rather than a constant the kernel reads,
/// and it reaches the inner `reactions.reactive_tp_flash` too.
pub const DEFAULT_CUBIC: Cubic = Cubic::Srk;

/// What the model answers with.
///
/// The loop's own [`crate::ph_flash_loop::PhFlashOutcome`] plus the warnings every registered
/// model carries; the fields are the same four because the loop's answer *is* the model's.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactivePhFlashResult {
    /// The temperature the loop stopped at.
    pub temperature: f64,
    /// `isConverged`. Also true where the bracket closed rather than the residual.
    pub converged: bool,
    /// `getOuterIterations`: the temperature steps taken, a path quantity.
    pub outer_iterations: u32,
    /// `getTotalInnerIterations`: every inner flash's passes, summed.
    pub total_inner_iterations: u32,
    /// Caveats: the spec's skipped input bounds, where an input the model resolves is absent.
    pub warnings: Vec<Warning>,
}

impl CalcResult for ReactivePhFlashResult {
    const CALC_ID: &'static str = "reactions.reactive_ph_flash";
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

/// `reactions.reactive_ph_flash`: the temperature at which a reactive fluid's thermochemical
/// enthalpy matches a specification, at fixed pressure.
///
/// `initial_temperature` is where the search starts, and it matters: the loop is a secant, so a
/// different start is a different path to the same answer - and where the fluid is stable the
/// answer may be one the path never reaches.
///
/// # Errors
/// [`AzothError::InvalidInput`] for a charged component, a shape disagreement, or a component
/// the databank does not carry; whatever the inner flash and the enthalpy raise.
#[allow(clippy::too_many_arguments)]
pub fn reactive_ph_flash(
    components: &[String],
    cubic: Cubic,
    initial_temperature: f64,
    pressure: f64,
    moles: &[f64],
    thermochemical_enthalpy: f64,
    max_phases: usize,
) -> Result<ReactivePhFlashResult> {
    let mut warnings = Vec::new();
    apply_checks(
        model_gen::REACTIVE_PH_FLASH_SPEC.input_checks(),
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

    // The formation column, which the thermochemical convention is built on. Read here rather
    // than beside the enthalpy because it is the caller's number that carries it.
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
        let inventory: f64 = moles.iter().zip(&formation).map(|(n, d_hf)| n * d_hf).sum();
        let composition: Vec<f64> = moles.iter().map(|n| n / total_moles).collect();
        let sensible = (thermochemical_enthalpy - inventory) / total_moles;
        let flashed = azoth_eos::ph_flash::ph_flash(
            &mixture,
            &ideal,
            pascals(pressure),
            joules_per_mole(sensible),
            &composition,
        )?;
        return Ok(ReactivePhFlashResult {
            temperature: flashed.temperature.value,
            converged: true,
            outer_iterations: 1,
            total_inner_iterations: 0,
            warnings,
        });
    }

    let components = components.to_vec();
    let moles = moles.to_vec();
    let mut inner = |temperature: f64| -> Result<PhState> {
        let outcome = reactive_tp_flash(
            &components,
            cubic,
            temperature,
            pressure,
            &moles,
            max_phases,
        )?;
        let (enthalpy, _entropy, cp) = state_thermo(
            &mixture,
            &ideal,
            &outcome,
            temperature,
            pressure,
            &formation,
        )?;
        Ok(PhState {
            iterations: outcome.total_iterations,
            thermochemical_enthalpy: enthalpy,
            cp,
        })
    };

    let outcome = solve_enthalpy_spec(initial_temperature, thermochemical_enthalpy, &mut inner)?;
    Ok(ReactivePhFlashResult {
        temperature: outcome.temperature,
        converged: outcome.converged,
        outer_iterations: outcome.outer_iterations,
        total_inner_iterations: outcome.total_inner_iterations,
        warnings,
    })
}

/// One flashed state's thermochemical enthalpy, entropy and heat capacity.
///
/// Each phase's molar state is taken at its own composition and the cubic's vapour root, and
/// weighted by its moles; the formation inventory is added to the enthalpy over the same rows.
/// The class's own `getFormationEnthalpyInventory` and `getThermochemicalEnthalpy` are this,
/// one phase object at a time.
pub(crate) fn state_thermo(
    mixture: &Mixture,
    ideal: &IdealGasModel,
    outcome: &ReactiveTpFlashResult,
    temperature: f64,
    pressure: f64,
    formation: &[f64],
) -> Result<(f64, f64, f64)> {
    let reduced = mixture.reduced_parameters(kelvins(temperature), pascals(pressure))?;
    let mut sensible = 0.0_f64;
    let mut entropy = 0.0_f64;
    let mut heat_capacity = 0.0_f64;
    let mut inventory = 0.0_f64;

    for row in &outcome.phase_moles {
        let total: f64 = row.iter().sum();
        if total <= 0.0 {
            continue;
        }
        let composition: Vec<f64> = row.iter().map(|moles| moles / total).collect();
        let z = mixture
            .phase_state(&reduced, &composition, RootSide::Vapour)?
            .z;
        let state = molar_enthalpy_entropy(
            mixture,
            ideal,
            kelvins(temperature),
            pascals(pressure),
            &composition,
            z,
        )?;
        sensible += total * state.h.value;
        entropy += total * state.s.value;
        heat_capacity += total * state.cp.value;
        for (moles, d_hf) in row.iter().zip(formation) {
            inventory += moles * d_hf;
        }
    }
    Ok((sensible + inventory, entropy, heat_capacity))
}
