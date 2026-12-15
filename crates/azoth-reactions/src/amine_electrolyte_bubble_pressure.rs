//! `reactions.amine_electrolyte_bubble_pressure` - the coupled incipient-vapour pressure.
//!
//! At a trial pressure the analytical liquid is brought to closed chemical equilibrium at
//! that `(T, P)`, and the incipient vapour is the derivative-free fixed point
//! `y_i ∝ x_i phi_i^liquid / phi_i^vapour(y)` over the neutral components with ions held at
//! zero. The bubble condition is `sum_i x_i phi_i^liquid / phi_i^vapour = 1`; the pressure
//! is bracketed and refined without ever flashing a finite vapour fraction.

use azoth_core::units::{Pressure, ThermodynamicTemperature, pascals};
use azoth_core::{AzothError, CalcResult, Result, Warning, apply_checks};
use azoth_eos::RootSide;

use crate::amine_electrolyte_coupled::{
    CHARGE_TOLERANCE_MOLES, ELEMENT_BALANCE_TOLERANCE_MOLES, REACTION_LOG_RESIDUAL_TOLERANCE,
    charge_moles, component_index, element_residual, ion_mask, normalise_amounts,
    screen_second_liquid,
};
use crate::amine_electrolyte_speciation::ElectrolyteContext;
use crate::amine_electrolyte_tp_flash::{validate_chemistry, validate_moles};

const INCIPIENT_VAPOUR_ITERATIONS: u32 = 100;
const INCIPIENT_VAPOUR_TOLERANCE: f64 = 1.0e-12;
const BUBBLE_PRESSURE_ITERATIONS: u32 = 60;
const BUBBLE_RESIDUAL_TOLERANCE: f64 = 1.0e-9;
const BUBBLE_BRACKET_RELATIVE_TOLERANCE: f64 = 1.0e-9;
const PRESSURE_SCAN_FACTOR: f64 = 10.0;
const PRESSURE_LOW_LIMIT: f64 = 1.0e-2;
const PRESSURE_HIGH_LIMIT: f64 = 1.0e9;

/// Result of `reactions.amine_electrolyte_bubble_pressure`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmineElectrolyteBubblePressureResult {
    /// Bubble-point pressure, Pa.
    pub bubble_pressure: Pressure,
    /// Incipient vapour composition, one entry per caller component (ions zero).
    pub incipient_vapour_composition: Vec<f64>,
    /// Chemically equilibrated liquid composition at the bubble point.
    pub equilibrated_liquid_composition: Vec<f64>,
    /// `sum_i x_i phi_i^liquid / phi_i^vapour - 1` at the returned pressure.
    pub saturation_residual: f64,
    /// Largest `|ln Q - ln K|` over the active reactions in the liquid.
    pub max_reaction_log_residual: f64,
    /// Largest non-charge element-balance residual against the analytical liquid, mol.
    pub max_element_residual: f64,
    /// Absolute net charge of the equilibrium liquid, mol of elementary charge.
    pub max_charge_moles: f64,
    /// Pressure and incipient-vapour evaluations taken.
    pub iterations: u32,
    /// Caveats.
    pub warnings: Vec<Warning>,
}

impl CalcResult for AmineElectrolyteBubblePressureResult {
    const CALC_ID: &'static str = "reactions.amine_electrolyte_bubble_pressure";
    const FIELDS: &'static [&'static str] = &[
        "bubble_pressure",
        "incipient_vapour_composition",
        "equilibrated_liquid_composition",
        "saturation_residual",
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

struct BubbleEvaluation {
    pressure: f64,
    residual: f64,
    x_vapour: Vec<f64>,
    x_liquid: Vec<f64>,
    liquid_amounts: Vec<f64>,
    liquid_ln_phi: Vec<f64>,
    diagnostics: crate::amine_electrolyte_speciation::Diagnostics,
    context: ElectrolyteContext,
}

fn incipient_vapour(
    context: &ElectrolyteContext,
    x_liquid: &[f64],
    liquid_ln_phi: &[f64],
) -> Result<(Vec<f64>, f64, u32)> {
    let n = x_liquid.len();
    let ions = ion_mask(context);
    let water = component_index(context, "water")?;
    let co2 = component_index(context, "CO2")?;
    let mut y = vec![0.0; n];
    y[co2] = 0.9999;
    y[water] = 0.0001;
    let mut change = 0.0_f64;
    let mut sum: f64;
    for step in 1..=INCIPIENT_VAPOUR_ITERATIONS {
        let vapour = context.phase_state(&y, RootSide::Vapour)?;
        let mut raw = vec![0.0; n];
        sum = 0.0;
        for index in 0..n {
            if ions[index] {
                raw[index] = 0.0;
                continue;
            }
            let value = x_liquid[index] * (liquid_ln_phi[index] - vapour.ln_phi[index]).exp();
            if !value.is_finite() || value < 0.0 {
                return Err(AzothError::property_unavailable(
                    "amine electrolyte",
                    "an incipient vapour trial",
                    format!("the trial weight {value} at component {index} is not physical"),
                ));
            }
            raw[index] = value;
            sum += value;
        }
        if !sum.is_finite() || sum <= 0.0 {
            return Err(AzothError::property_unavailable(
                "amine electrolyte",
                "an incipient vapour trial",
                format!("the trial weight sum {sum} is not positive"),
            ));
        }
        change = 0.0;
        for index in 0..n {
            let updated = raw[index] / sum;
            change = change.max((updated - y[index]).abs());
            y[index] = updated;
        }
        if change < INCIPIENT_VAPOUR_TOLERANCE {
            return Ok((y, sum, step));
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: INCIPIENT_VAPOUR_ITERATIONS,
        residual: change,
        tolerance: INCIPIENT_VAPOUR_TOLERANCE,
    })
}

fn evaluate_pressure(
    components: &[String],
    feed: &[f64],
    temperature: ThermodynamicTemperature,
    pressure_pa: f64,
    start_species: Option<&[f64]>,
) -> Result<BubbleEvaluation> {
    let context = ElectrolyteContext::new(components, temperature, pascals(pressure_pa))?;
    let start = start_species.unwrap_or(feed);
    let (amounts, diagnostics, _, _) = context.solve_certified_from(feed, start)?;
    if diagnostics.max_reaction_log_residual > REACTION_LOG_RESIDUAL_TOLERANCE
        || diagnostics.net_charge_moles.abs() > CHARGE_TOLERANCE_MOLES
    {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a certified equilibrium liquid",
            format!(
                "reaction residual {}, charge {} mol",
                diagnostics.max_reaction_log_residual, diagnostics.net_charge_moles
            ),
        ));
    }
    let x_liquid = normalise_amounts(&amounts);
    let liquid_state = context.phase_state(&x_liquid, RootSide::Liquid)?;
    let liquid_ln_phi = liquid_state.ln_phi;
    let (x_vapour, sum, _vapour_iterations) =
        incipient_vapour(&context, &x_liquid, &liquid_ln_phi)?;
    Ok(BubbleEvaluation {
        pressure: pressure_pa,
        residual: sum - 1.0,
        x_vapour,
        x_liquid,
        liquid_amounts: amounts,
        liquid_ln_phi,
        diagnostics,
        context,
    })
}

/// Bracket and refine the incipient-vapour pressure.
///
/// # Errors
/// `InvalidInput` for another chemistry/slate, a shape disagreement or a non-positive
/// amount; `PropertyUnavailable` for an unstable liquid screen; `SolverNotConverged` when
/// no bracket exists or the refinement does not settle.
#[allow(non_snake_case)] // `T` is the symbol in the chemistry
pub fn amine_electrolyte_bubble_pressure(
    chemistry: &str,
    components: &[String],
    moles: &[f64],
    T: ThermodynamicTemperature,
) -> Result<AmineElectrolyteBubblePressureResult> {
    let spec = &crate::model_gen::AMINE_ELECTROLYTE_BUBBLE_PRESSURE_SPEC;
    let mut warnings = Vec::new();
    apply_checks(
        spec.input_checks(),
        |quantity| match quantity {
            "T" => Some(T.value),
            _ => None,
        },
        &mut warnings,
    )?;
    validate_chemistry(chemistry)?;
    validate_moles(components, moles)?;

    let mut iterations = 0_u32;
    let mut last_species: Option<Vec<f64>> = None;
    let mut evaluate = |pressure: f64| -> Result<BubbleEvaluation> {
        iterations += 1;
        let evaluation =
            evaluate_pressure(components, moles, T, pressure, last_species.as_deref())?;
        last_species = Some(evaluation.liquid_amounts.clone());
        Ok(evaluation)
    };

    let mut pressure = 1.0e5;
    let low = evaluate(pressure)?;
    if low.residual.abs() <= BUBBLE_RESIDUAL_TOLERANCE {
        return finish(low, moles, iterations, &warnings);
    }
    let mut high: Option<BubbleEvaluation> = None;
    let mut lower: Option<BubbleEvaluation> = None;
    if low.residual > 0.0 {
        lower = Some(low);
        loop {
            pressure *= PRESSURE_SCAN_FACTOR;
            if pressure > PRESSURE_HIGH_LIMIT {
                break;
            }
            let upper = evaluate(pressure)?;
            if upper.residual.abs() <= BUBBLE_RESIDUAL_TOLERANCE {
                return finish(upper, moles, iterations, &warnings);
            }
            if upper.residual < 0.0 {
                high = Some(upper);
                break;
            }
            lower = Some(upper);
        }
    } else {
        high = Some(low);
        loop {
            pressure /= PRESSURE_SCAN_FACTOR;
            if pressure < PRESSURE_LOW_LIMIT {
                break;
            }
            let candidate = evaluate(pressure)?;
            if candidate.residual.abs() <= BUBBLE_RESIDUAL_TOLERANCE {
                return finish(candidate, moles, iterations, &warnings);
            }
            if candidate.residual > 0.0 {
                lower = Some(candidate);
                break;
            }
            high = Some(candidate);
        }
    }
    let (Some(low), Some(high)) = (lower, high) else {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a bubble-point pressure bracket",
            "the saturation residual does not change sign over the pressure scan",
        ));
    };

    let mut a = low.pressure;
    let mut b = high.pressure;
    let mut fa = low.residual;
    let mut fb = high.residual;
    let mut best = low;
    for _ in 0..BUBBLE_PRESSURE_ITERATIONS {
        let denominator = fb - fa;
        let linear = if denominator.abs() > 0.0 && denominator.is_finite() {
            a - fa * (b - a) / denominator
        } else {
            0.5 * (a + b)
        };
        let candidate_pressure = if linear > a.min(b) && linear < a.max(b) {
            linear
        } else {
            0.5 * (a + b)
        };
        let evaluation = evaluate(candidate_pressure)?;
        let residual = evaluation.residual;
        let width = (b - a).abs();
        if residual.abs() <= BUBBLE_RESIDUAL_TOLERANCE
            || width <= BUBBLE_BRACKET_RELATIVE_TOLERANCE * candidate_pressure.abs().max(1.0)
        {
            return finish(evaluation, moles, iterations, &warnings);
        }
        if (residual > 0.0) == (fa > 0.0) {
            a = candidate_pressure;
            fa = residual;
            fb *= 0.5;
        } else {
            b = candidate_pressure;
            fb = residual;
            fa *= 0.5;
        }
        best = evaluation;
    }
    let _ = best;
    Err(AzothError::SolverNotConverged {
        iterations: BUBBLE_PRESSURE_ITERATIONS,
        residual: fb,
        tolerance: BUBBLE_RESIDUAL_TOLERANCE,
    })
}

fn finish(
    evaluation: BubbleEvaluation,
    feed: &[f64],
    iterations: u32,
    input_warnings: &[Warning],
) -> Result<AmineElectrolyteBubblePressureResult> {
    screen_second_liquid(
        &evaluation.context,
        &evaluation.x_liquid,
        &evaluation.liquid_ln_phi,
        Some(&evaluation.x_vapour),
    )?;
    let element = element_residual(&evaluation.context, &evaluation.liquid_amounts, feed);
    let charge = charge_moles(&evaluation.context, &evaluation.liquid_amounts);
    if element > ELEMENT_BALANCE_TOLERANCE_MOLES || charge.abs() > CHARGE_TOLERANCE_MOLES {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a bubble-point liquid",
            format!("element residual {element} mol, charge {charge} mol"),
        ));
    }
    let mut warnings = input_warnings.to_vec();
    warnings.extend(evaluation.context.preflight_warnings.iter().cloned());
    Ok(AmineElectrolyteBubblePressureResult {
        bubble_pressure: pascals(evaluation.pressure),
        incipient_vapour_composition: evaluation.x_vapour,
        equilibrated_liquid_composition: evaluation.x_liquid,
        saturation_residual: evaluation.residual,
        max_reaction_log_residual: evaluation.diagnostics.max_reaction_log_residual,
        max_element_residual: element,
        max_charge_moles: charge.abs(),
        iterations,
        warnings,
    })
}
