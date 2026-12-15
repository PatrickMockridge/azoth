//! `reactions.amine_electrolyte_tp_flash` - coupled vapour-aqueous equilibrium and MDEA
//! chemistry.
//!
//! The reference point is NeqSim's `AmineSystem.runTPflash` with the coupled inventory
//! refinement of `ReactiveAmineFlash.solve` and `TPflash.refineIonicGasAqueousEndpoint`
//! (PR #5951, commit `2644bcd`), over the closed eight-species MDEA/CO2/water slate of
//! `reactions.amine_electrolyte_speciation`. The outer loop alternates the ionic
//! gas/aqueous phase projection with one fixed-activity reaction step and checks both the
//! phase fugacity and the reaction/charge/element residuals on the same state.

use azoth_core::units::{MolarEnergy, Pressure, ThermodynamicTemperature, joules_per_mole};
use azoth_core::{AzothError, CalcResult, Result, Warning, apply_checks};
use azoth_eos::RootSide;

use crate::amine_electrolyte_coupled::{
    CHARGE_TOLERANCE_MOLES, ELEMENT_BALANCE_TOLERANCE_MOLES, EXTRAPOLATION_PERIOD,
    GAS_ION_TOLERANCE, MAX_COUPLED_ITERATIONS, PHASE_LOG_FUGACITY_TOLERANCE,
    REACTION_LOG_RESIDUAL_TOLERANCE, charge_moles, component_index, element_residual,
    extrapolation_factor, ion_mask, mixture_molar_enthalpy, normalise_amounts,
    phase_log_fugacity_residual, project_phase_split, screen_second_liquid, screen_vapor,
};
use crate::amine_electrolyte_speciation::ElectrolyteContext;
use crate::unported;

const CHEMISTRY_SUPPORTED: &str = "mdea_co2_water";

/// Result of `reactions.amine_electrolyte_tp_flash`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineElectrolyteTpFlashResult {
    /// Number of phases at the answer: one aqueous phase or gas plus aqueous.
    pub phase_count: u32,
    /// Phase labels in the phase order: `["gas", "aqueous"]` or `["aqueous"]`.
    pub phase_type: Vec<String>,
    /// Mole fraction of the overall mixture in each phase.
    pub phase_fractions: Vec<f64>,
    /// Each phase's component amounts, one row per phase, one column per caller component.
    pub phase_moles: Vec<Vec<f64>>,
    /// Each phase's composition, one row per phase, one column per caller component.
    pub phase_composition: Vec<Vec<f64>>,
    /// Gas-phase mole fraction, or zero for the single aqueous phase.
    pub vapour_fraction: f64,
    /// Molar enthalpy of the phase mixture, weighted by phase amounts.
    pub molar_enthalpy: MolarEnergy,
    /// Activity-based pH of the aqueous phase.
    pub aqueous_ph: f64,
    /// `x_CO2` of phase 0 times pressure, in Pa.
    pub co2_partial_pressure: Pressure,
    /// Largest molecular `|ln(x_g phi_g / x_a phi_a)|`; zero for one phase.
    pub max_log_fugacity_residual: f64,
    /// Largest `|ln Q - ln K|` over the active reactions at the answer.
    pub max_reaction_log_residual: f64,
    /// Largest non-charge element-balance residual against the feed, in mol.
    pub max_element_residual: f64,
    /// Absolute net charge of the phase inventory, in mol of elementary charge.
    pub max_charge_moles: f64,
    /// Chemistry updates applied by the coupled loop.
    pub iterations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineElectrolyteTpFlashResult {
    const CALC_ID: &'static str = "reactions.amine_electrolyte_tp_flash";
    const FIELDS: &'static [&'static str] = &[
        "phase_count",
        "phase_type",
        "phase_fractions",
        "phase_moles",
        "phase_composition",
        "vapour_fraction",
        "molar_enthalpy",
        "aqueous_ph",
        "co2_partial_pressure",
        "max_log_fugacity_residual",
        "max_reaction_log_residual",
        "max_element_residual",
        "max_charge_moles",
        "iterations",
        "warnings",
    ];

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

pub(crate) fn validate_chemistry(chemistry: &str) -> Result<()> {
    match chemistry {
        CHEMISTRY_SUPPORTED => Ok(()),
        "mea_co2_water" => Err(unported::refuse("chemistry=mea_co2_water")),
        "dea_co2_water" => Err(unported::refuse("chemistry=dea_co2_water")),
        "mdea_co2_h2s_water" => Err(unported::refuse("chemistry=mdea_co2_h2s_water")),
        "mdea_piperazine_co2_water" => Err(unported::refuse("chemistry=mdea_piperazine_co2_water")),
        other => Err(AzothError::invalid_input(
            "chemistry",
            format!("`{other}` is not a declared electrolyte chemistry"),
        )),
    }
}

pub(crate) fn validate_moles(components: &[String], moles: &[f64]) -> Result<()> {
    if moles.len() != components.len() {
        return Err(AzothError::invalid_input(
            "moles",
            format!(
                "{} component(s) and {} mole amount(s)",
                components.len(),
                moles.len()
            ),
        ));
    }
    for (index, amount) in moles.iter().enumerate() {
        if !amount.is_finite() || *amount <= 0.0 {
            return Err(AzothError::invalid_input(
                "moles",
                format!(
                    "amount {index} ({}) is {amount}; every species starts positive and finite",
                    components[index]
                ),
            ));
        }
    }
    Ok(())
}

enum SingleOutcome {
    Single(AmineElectrolyteTpFlashResult),
    Split(crate::amine_electrolyte_coupled::PhaseSplit),
}

fn build_single(
    context: &ElectrolyteContext,
    feed: &[f64],
    amounts: &[f64],
    iterations: u32,
    extra_warnings: &[Warning],
) -> Result<AmineElectrolyteTpFlashResult> {
    let x = normalise_amounts(amounts);
    let state = context.phase_state(&x, RootSide::Liquid)?;
    let ln_gamma = context.ln_gamma(&state.ln_phi);
    let diagnostics = context.evaluate_with_ln_gamma(amounts, feed, &x, &ln_gamma)?;
    let charge = charge_moles(context, amounts);
    let element = element_residual(context, amounts, feed);
    if diagnostics.max_reaction_log_residual > REACTION_LOG_RESIDUAL_TOLERANCE
        || charge.abs() > CHARGE_TOLERANCE_MOLES
        || element > ELEMENT_BALANCE_TOLERANCE_MOLES
    {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a coupled chemical equilibrium",
            format!(
                "reaction residual {}, charge {} mol, element residual {} mol",
                diagnostics.max_reaction_log_residual, charge, element
            ),
        ));
    }
    let ph = context.activity_ph(&x, &ln_gamma)?;
    let co2 = component_index(context, "CO2")?;
    let enthalpy = mixture_molar_enthalpy(
        context,
        context.temperature(),
        &[(amounts.iter().sum::<f64>(), &x, &state)],
    )?;
    let mut warnings = context.preflight_warnings.clone();
    warnings.extend(extra_warnings.iter().cloned());
    Ok(AmineElectrolyteTpFlashResult {
        phase_count: 1,
        phase_type: vec!["aqueous".to_string()],
        phase_fractions: vec![1.0],
        phase_moles: vec![amounts.to_vec()],
        phase_composition: vec![x.clone()],
        vapour_fraction: 0.0,
        molar_enthalpy: joules_per_mole(enthalpy),
        aqueous_ph: ph,
        co2_partial_pressure: azoth_core::units::pascals(x[co2] * context.pressure().value),
        max_log_fugacity_residual: 0.0,
        max_reaction_log_residual: diagnostics.max_reaction_log_residual,
        max_element_residual: element,
        max_charge_moles: charge.abs(),
        iterations,
        warnings,
    })
}

fn attempt_single(
    context: &ElectrolyteContext,
    feed: &[f64],
    work: &[f64],
) -> Result<SingleOutcome> {
    let (amounts, _, iterations, solved_warnings) = context.solve_certified_from(feed, work)?;
    let x = normalise_amounts(&amounts);
    let state = context.phase_state(&x, RootSide::Liquid)?;
    let vapor = screen_vapor(context, &x, &state.ln_phi)?;
    if vapor.unstable {
        if let Some(trial) = vapor.trial_composition {
            let overall = normalise_amounts(work);
            if let Some(split) = project_phase_split(context, &overall, &trial, &x)? {
                return Ok(SingleOutcome::Split(split));
            }
        }
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a stable single aqueous phase",
            format!(
                "the vapour tangent-plane trial is unstable at distance {} but no \
                 gas/aqueous split was found",
                vapor.minimum_distance
            ),
        ));
    }
    screen_second_liquid(context, &x, &state.ln_phi, None)?;
    let result = build_single(context, feed, &amounts, iterations, &solved_warnings)?;
    Ok(SingleOutcome::Single(result))
}

fn solve_two_phase(
    context: &ElectrolyteContext,
    feed: &[f64],
    initial_split: crate::amine_electrolyte_coupled::PhaseSplit,
) -> Result<AmineElectrolyteTpFlashResult> {
    let n = feed.len();
    let ions = ion_mask(context);
    let mut work = feed.to_vec();
    let mut split = initial_split;
    let mut previous_delta = vec![0.0; n];
    let mut iterations = 0_u32;
    loop {
        let total: f64 = work.iter().sum();
        let overall = normalise_amounts(&work);
        let projected = project_phase_split(context, &overall, &split.x_gas, &split.x_aqueous)?;
        split = match projected {
            Some(split) => split,
            None => match attempt_single(context, feed, &work)? {
                SingleOutcome::Single(result) => return Ok(result),
                SingleOutcome::Split(split) => split,
            },
        };
        let beta = split.beta_gas;
        let gas_moles: Vec<f64> = split.x_gas.iter().map(|x| total * beta * x).collect();
        let aqueous_moles: Vec<f64> = split
            .x_aqueous
            .iter()
            .map(|x| total * (1.0 - beta) * x)
            .collect();
        let ln_gamma = context.ln_gamma(&split.ln_phi_aqueous);
        let diagnostics = context.evaluate_with_ln_gamma(
            &aqueous_moles,
            &aqueous_moles,
            &split.x_aqueous,
            &ln_gamma,
        )?;
        let phase_res = phase_log_fugacity_residual(
            &split.x_gas,
            &split.ln_phi_gas,
            &split.x_aqueous,
            &split.ln_phi_aqueous,
            &ions,
        );
        let charge = charge_moles(context, &aqueous_moles);
        let element = element_residual(context, &work, feed);
        let gas_ion_max = ions
            .iter()
            .zip(&split.x_gas)
            .filter(|(ion, _)| **ion)
            .map(|(_, x)| *x)
            .fold(0.0_f64, f64::max);
        if diagnostics.max_reaction_log_residual <= REACTION_LOG_RESIDUAL_TOLERANCE
            && charge.abs() <= CHARGE_TOLERANCE_MOLES
            && element <= ELEMENT_BALANCE_TOLERANCE_MOLES
            && phase_res <= PHASE_LOG_FUGACITY_TOLERANCE
            && gas_ion_max <= GAS_ION_TOLERANCE
        {
            let gas_state = context.phase_state(&split.x_gas, RootSide::Vapour)?;
            let aqueous_state = context.phase_state(&split.x_aqueous, RootSide::Liquid)?;
            let final_phase_res = phase_log_fugacity_residual(
                &split.x_gas,
                &gas_state.ln_phi,
                &split.x_aqueous,
                &aqueous_state.ln_phi,
                &ions,
            );
            let final_ln_gamma = context.ln_gamma(&aqueous_state.ln_phi);
            let final_diagnostics = context.evaluate_with_ln_gamma(
                &aqueous_moles,
                &aqueous_moles,
                &split.x_aqueous,
                &final_ln_gamma,
            )?;
            let total_phase_moles: Vec<f64> = gas_moles
                .iter()
                .zip(&aqueous_moles)
                .map(|(gas, aqueous)| gas + aqueous)
                .collect();
            let final_element = element_residual(context, &total_phase_moles, feed);
            let final_charge = charge_moles(context, &total_phase_moles);
            screen_second_liquid(
                context,
                &split.x_aqueous,
                &aqueous_state.ln_phi,
                Some(&split.x_gas),
            )?;
            let ph = context.activity_ph(&split.x_aqueous, &final_ln_gamma)?;
            let co2 = component_index(context, "CO2")?;
            let co2_pressure =
                azoth_core::units::pascals(split.x_gas[co2] * context.pressure().value);
            let enthalpy = mixture_molar_enthalpy(
                context,
                context.temperature(),
                &[
                    (total * beta, &split.x_gas, &gas_state),
                    (total * (1.0 - beta), &split.x_aqueous, &aqueous_state),
                ],
            )?;
            return Ok(AmineElectrolyteTpFlashResult {
                phase_count: 2,
                phase_type: vec!["gas".to_string(), "aqueous".to_string()],
                phase_fractions: vec![beta, 1.0 - beta],
                phase_moles: vec![gas_moles, aqueous_moles],
                phase_composition: vec![split.x_gas, split.x_aqueous],
                vapour_fraction: beta,
                molar_enthalpy: joules_per_mole(enthalpy),
                aqueous_ph: ph,
                co2_partial_pressure: co2_pressure,
                max_log_fugacity_residual: final_phase_res,
                max_reaction_log_residual: final_diagnostics.max_reaction_log_residual,
                max_element_residual: final_element,
                max_charge_moles: final_charge.abs(),
                iterations,
                warnings: context.preflight_warnings.clone(),
            });
        }
        let new_aqueous = context.reaction_step(&aqueous_moles, &ln_gamma)?;
        let delta: Vec<f64> = new_aqueous
            .iter()
            .zip(&aqueous_moles)
            .map(|(new, old)| new - old)
            .collect();
        let mut factor = 1.0;
        if iterations % EXTRAPOLATION_PERIOD == EXTRAPOLATION_PERIOD - 1 {
            factor = extrapolation_factor(&previous_delta, &delta);
        }
        for index in 0..n {
            if work[index] + factor * delta[index] <= 0.0 {
                factor = 1.0;
                break;
            }
        }
        for index in 0..n {
            work[index] += factor * delta[index];
        }
        previous_delta = delta;
        iterations += 1;
        if iterations >= MAX_COUPLED_ITERATIONS {
            return Err(AzothError::SolverNotConverged {
                iterations: MAX_COUPLED_ITERATIONS,
                residual: diagnostics.max_reaction_log_residual,
                tolerance: REACTION_LOG_RESIDUAL_TOLERANCE,
            });
        }
    }
}

/// The coupled vapour-aqueous flash of the closed MDEA/CO2/water electrolyte slate.
///
/// # Errors
/// `InvalidInput` for another chemistry or slate, a shape disagreement or a non-positive
/// amount; `PropertyUnavailable` for an unstable phase the screen cannot resolve, a
/// second liquid, or an out-of-band pH; `SolverNotConverged` when the coupled loop or a
/// screen does not settle.
#[allow(non_snake_case)] // `T` and `P` are the symbols in the chemistry
pub fn amine_electrolyte_tp_flash(
    chemistry: &str,
    components: &[String],
    moles: &[f64],
    T: ThermodynamicTemperature,
    P: Pressure,
) -> Result<AmineElectrolyteTpFlashResult> {
    let spec = &crate::model_gen::AMINE_ELECTROLYTE_TP_FLASH_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            "P" => Some(P.value),
            _ => None,
        },
        &mut warnings,
    )?;
    validate_chemistry(chemistry)?;
    validate_moles(components, moles)?;

    let context = ElectrolyteContext::new(components, T, P)?;
    let total: f64 = moles.iter().sum();
    let overall: Vec<f64> = moles.iter().map(|value| value / total).collect();
    let ions = ion_mask(&context);
    let molecular_sum: f64 = overall
        .iter()
        .zip(&ions)
        .filter(|(_, ion)| !**ion)
        .map(|(value, _)| *value)
        .sum();
    if molecular_sum <= 0.0 {
        return Err(AzothError::invalid_input(
            "moles",
            "the overall composition has no molecular component",
        ));
    }
    let gas_seed: Vec<f64> = overall
        .iter()
        .zip(&ions)
        .map(|(value, ion)| if *ion { 0.0 } else { value / molecular_sum })
        .collect();
    if let Some(split) = project_phase_split(&context, &overall, &gas_seed, &overall)? {
        solve_two_phase(&context, moles, split)
    } else {
        match attempt_single(&context, moles, moles)? {
            SingleOutcome::Single(result) => Ok(result),
            SingleOutcome::Split(split) => solve_two_phase(&context, moles, split),
        }
    }
}
