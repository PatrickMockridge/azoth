//! Shared coupled phase/chemistry operations for the amine electrolyte models.
//!
//! The phase split is the ionic Rachford-Rice projection of NeqSim's
//! `TPflash.refineIonicGasAqueousEndpoint` (PR #5951, commit `2644bcd`): molecular K-values
//! come from the electrolyte-CPA fugacity coefficients of the two phases, ions are confined to
//! the aqueous phase with `K = 0`, and beta is the constrained Rachford-Rice bisection. The
//! chemistry alternates through `ElectrolyteContext::reaction_step` at the phase's activity
//! coefficients. The outer map is NeqSim's `ReactiveAmineFlash.solve`: project, certify the
//! reaction residual on the phase-equilibrated state, apply one chemistry update, and
//! extrapolate every fourth update with the bounded dominant-eigenvalue factor.
//!
//! The tangent-plane screen is derivative-free fixed-point iteration of
//! `w_i = x_i phi_i^reference / phi_i^trial` on a candidate root. A negative distance is an
//! unexpected phase; a screen that does not converge, or whose seeds disagree, is refused
//! rather than read as stable.

use azoth_core::units::ThermodynamicTemperature;
use azoth_core::{AzothError, Result};
use azoth_eos::molar_enthalpy_entropy::molar_enthalpy_entropy;
use azoth_eos::{PhaseState, RootSide};

use crate::amine_electrolyte_speciation::ElectrolyteContext;

pub(crate) const MAX_COUPLED_ITERATIONS: u32 = 200;
pub(crate) const INNER_PHASE_ITERATIONS: u32 = 100;
pub(crate) const INNER_PHASE_TOLERANCE: f64 = 1.0e-12;
pub(crate) const PHASE_FRACTION_FLOOR: f64 = 1.0e-12;
pub(crate) const K_FLOOR: f64 = 1.0e-50;
pub(crate) const K_CEILING: f64 = 1.0e50;

pub(crate) const REACTION_LOG_RESIDUAL_TOLERANCE: f64 = 2.0e-6;
pub(crate) const CHARGE_TOLERANCE_MOLES: f64 = 1.0e-10;
pub(crate) const ELEMENT_BALANCE_TOLERANCE_MOLES: f64 = 1.0e-8;
pub(crate) const PHASE_LOG_FUGACITY_TOLERANCE: f64 = 1.0e-8;

pub(crate) const EXTRAPOLATION_PERIOD: u32 = 4;
pub(crate) const MAX_EXTRAPOLATION_FACTOR: f64 = 12.0;

pub(crate) const SCREEN_MAX_STEPS: u32 = 300;
pub(crate) const SCREEN_FLOOR: f64 = 1.0e-50;
pub(crate) const SCREEN_CHANGE_TOLERANCE: f64 = 1.0e-10;
pub(crate) const SCREEN_DISTANCE_TOLERANCE: f64 = 1.0e-8;
pub(crate) const SCREEN_DISTANCE_CHANGE_TOLERANCE: f64 = 1.0e-11;
pub(crate) const SCREEN_AMBIGUITY_TOLERANCE: f64 = 1.0e-6;
pub(crate) const SCREEN_EARLY_CHANGE: f64 = 1.0e-6;
pub(crate) const SCREEN_EARLY_DISTANCE: f64 = 1.0e-4;
pub(crate) const SCREEN_PHASE_MATCH_TOLERANCE: f64 = 1.0e-5;
pub(crate) const GAS_ION_TOLERANCE: f64 = 1.0e-40;

/// One converged ionic gas/aqueous phase split.
#[derive(Debug, Clone)]
pub(crate) struct PhaseSplit {
    pub(crate) beta_gas: f64,
    pub(crate) x_gas: Vec<f64>,
    pub(crate) x_aqueous: Vec<f64>,
    pub(crate) ln_phi_gas: Vec<f64>,
    pub(crate) ln_phi_aqueous: Vec<f64>,
}

/// One tangent-plane stationary point.
#[derive(Debug, Clone)]
pub(crate) struct TrialPoint {
    pub(crate) distance: f64,
    pub(crate) composition: Vec<f64>,
}

/// The screen result for one candidate root.
#[derive(Debug, Clone)]
pub(crate) struct ScreenReport {
    pub(crate) unstable: bool,
    pub(crate) minimum_distance: f64,
    pub(crate) trial_composition: Option<Vec<f64>>,
}

/// Whether a component is an ion under the context's charge table.
pub(crate) fn ion_mask(context: &ElectrolyteContext) -> Vec<bool> {
    context
        .charges()
        .iter()
        .map(|charge| *charge != 0.0)
        .collect()
}

/// The index of `water`, which the screen uses as its seed's dilute component.
pub(crate) fn water_index(context: &ElectrolyteContext) -> Result<usize> {
    context
        .components()
        .iter()
        .position(|name| name == "water")
        .ok_or_else(|| {
            AzothError::invalid_input(
                "components",
                "the supported electrochemistry has no water component",
            )
        })
}

/// The molecular solutes other than water that seed the tangent-plane trials.
pub(crate) fn solute_seeds(
    context: &ElectrolyteContext,
    composition: &[f64],
    ions: &[bool],
    water: usize,
) -> Vec<usize> {
    (0..context.components().len())
        .filter(|&index| index != water && !ions[index] && composition[index] > SCREEN_FLOOR)
        .collect()
}

pub(crate) fn ionic_rachford_rice(z: &[f64], k: &[f64], beta: f64) -> f64 {
    z.iter()
        .zip(k)
        .map(|(overall, ratio)| {
            let difference = ratio - 1.0;
            overall * difference / (1.0 + beta * difference)
        })
        .sum()
}

pub(crate) fn solve_ionic_beta(z: &[f64], k: &[f64]) -> Option<f64> {
    let mut low = PHASE_FRACTION_FLOOR;
    let mut high = 1.0 - PHASE_FRACTION_FLOOR;
    let r_low = ionic_rachford_rice(z, k, low);
    let r_high = ionic_rachford_rice(z, k, high);
    if !r_low.is_finite() || !r_high.is_finite() || r_low <= 0.0 || r_high >= 0.0 {
        return None;
    }
    for _ in 0..INNER_PHASE_ITERATIONS {
        let middle = 0.5 * (low + high);
        let residual = ionic_rachford_rice(z, k, middle);
        if residual > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(0.5 * (low + high))
}

/// Project the current overall composition onto an ionic gas/aqueous split.
///
/// `None` is NeqSim's failed projection - no interior Rachford-Rice root exists - which the
/// caller reads as gas disappearance rather than as a numerical failure.
pub(crate) fn project_phase_split(
    context: &ElectrolyteContext,
    overall_z: &[f64],
    x_gas_seed: &[f64],
    x_aqueous_seed: &[f64],
) -> Result<Option<PhaseSplit>> {
    let n = overall_z.len();
    let ions = ion_mask(context);
    let mut x_gas = x_gas_seed.to_vec();
    let mut x_aqueous = x_aqueous_seed.to_vec();
    for _ in 1..=INNER_PHASE_ITERATIONS {
        let gas_state = context.phase_state(&x_gas, RootSide::Vapour)?;
        let aqueous_state = context.phase_state(&x_aqueous, RootSide::Liquid)?;
        let mut k = vec![0.0; n];
        for index in 0..n {
            if ions[index] {
                k[index] = 0.0;
            } else {
                let ratio = (aqueous_state.ln_phi[index] - gas_state.ln_phi[index]).exp();
                if !ratio.is_finite() || ratio <= 0.0 {
                    return Ok(None);
                }
                k[index] = ratio.clamp(K_FLOOR, K_CEILING);
            }
        }
        let Some(beta_gas) = solve_ionic_beta(overall_z, &k) else {
            return Ok(None);
        };
        let mut next_gas = vec![0.0; n];
        let mut next_aqueous = vec![0.0; n];
        let mut max_change = 0.0_f64;
        for index in 0..n {
            let denominator = 1.0 + beta_gas * (k[index] - 1.0);
            if !denominator.is_finite() || denominator <= 0.0 {
                return Ok(None);
            }
            let aqueous = overall_z[index] / denominator;
            let gas = k[index] * aqueous;
            max_change = max_change
                .max((aqueous - x_aqueous[index]).abs())
                .max((gas - x_gas[index]).abs());
            next_aqueous[index] = aqueous;
            next_gas[index] = gas;
        }
        x_gas = next_gas;
        x_aqueous = next_aqueous;
        if max_change < INNER_PHASE_TOLERANCE {
            return Ok(Some(PhaseSplit {
                beta_gas,
                x_gas,
                x_aqueous,
                ln_phi_gas: gas_state.ln_phi,
                ln_phi_aqueous: aqueous_state.ln_phi,
            }));
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: INNER_PHASE_ITERATIONS,
        residual: INNER_PHASE_TOLERANCE,
        tolerance: INNER_PHASE_TOLERANCE,
    })
}

/// One normalised tangent-plane trial on `side` from `seed_index`.
pub(crate) fn normalised_trial(
    context: &ElectrolyteContext,
    reference_x: &[f64],
    reference_ln_phi: &[f64],
    ions: &[bool],
    side: RootSide,
    seed_index: usize,
    water: usize,
) -> Result<TrialPoint> {
    let n = reference_x.len();
    let mut x: Vec<f64> = (0..n)
        .map(|index| {
            if ions[index] {
                SCREEN_FLOOR
            } else if index == seed_index {
                0.9999
            } else if index == water {
                0.0001
            } else {
                SCREEN_FLOOR
            }
        })
        .collect();
    let mut change = 0.0_f64;
    let mut previous_distance = f64::NAN;
    for _ in 1..=SCREEN_MAX_STEPS {
        let trial = context.phase_state(&x, side)?;
        let mut weights = vec![0.0; n];
        let mut total = 0.0_f64;
        for index in 0..n {
            if ions[index] || reference_x[index] <= SCREEN_FLOOR {
                continue;
            }
            let weight = reference_x[index] * (reference_ln_phi[index] - trial.ln_phi[index]).exp();
            if !weight.is_finite() || weight <= 0.0 {
                return Err(AzothError::property_unavailable(
                    "amine electrolyte",
                    "a tangent-plane screen",
                    format!("the trial weight {weight} at component {index} is not positive"),
                ));
            }
            weights[index] = weight;
            total += weight;
        }
        if !total.is_finite() || total <= 0.0 {
            return Err(AzothError::property_unavailable(
                "amine electrolyte",
                "a tangent-plane screen",
                format!("the trial weight sum {total} is not positive"),
            ));
        }
        change = 0.0;
        for index in 0..n {
            let updated = (weights[index] / total).max(SCREEN_FLOOR);
            change = change.max((updated - x[index]).abs());
            x[index] = updated;
        }
        let distance = -total.ln();
        let distance_change = if previous_distance.is_finite() {
            (distance - previous_distance).abs()
        } else {
            f64::INFINITY
        };
        previous_distance = distance;
        if change < SCREEN_CHANGE_TOLERANCE
            || (change < SCREEN_EARLY_CHANGE && distance.abs() > SCREEN_EARLY_DISTANCE)
            || (distance_change < SCREEN_DISTANCE_CHANGE_TOLERANCE
                && distance.abs() > SCREEN_EARLY_DISTANCE)
        {
            return Ok(TrialPoint {
                distance,
                composition: x,
            });
        }
    }
    Err(AzothError::SolverNotConverged {
        iterations: SCREEN_MAX_STEPS,
        residual: change,
        tolerance: SCREEN_CHANGE_TOLERANCE,
    })
}

fn screen_root(
    context: &ElectrolyteContext,
    reference_x: &[f64],
    reference_ln_phi: &[f64],
    side: RootSide,
    excluded: Option<&[f64]>,
) -> Result<ScreenReport> {
    let ions = ion_mask(context);
    let water = water_index(context)?;
    let seeds = solute_seeds(context, reference_x, &ions, water);
    if seeds.is_empty() {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a tangent-plane screen",
            "the phase has no molecular solute to seed a trial",
        ));
    }
    let mut distances = Vec::with_capacity(seeds.len());
    let mut trial_composition = None;
    let mut minimum = f64::INFINITY;
    for seed in seeds {
        let point = normalised_trial(
            context,
            reference_x,
            reference_ln_phi,
            &ions,
            side,
            seed,
            water,
        )?;
        if let Some(known) = excluded {
            let matches = point
                .composition
                .iter()
                .zip(known)
                .all(|(trial, known)| (trial - known).abs() <= SCREEN_PHASE_MATCH_TOLERANCE);
            if matches {
                continue;
            }
        }
        distances.push(point.distance);
        if point.distance < minimum {
            minimum = point.distance;
            trial_composition = Some(point.composition);
        }
    }
    if distances.is_empty() {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            "no trial is distinct from the known coexisting phase",
        ));
    }
    let spread = distances.iter().copied().fold(f64::NEG_INFINITY, f64::max) - minimum;
    if spread > SCREEN_AMBIGUITY_TOLERANCE {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            format!("the screen's seeds disagree by {spread} in tangent-plane distance"),
        ));
    }
    if minimum.abs() <= SCREEN_DISTANCE_TOLERANCE {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            format!("the tangent-plane distance {minimum} is inside the screen tolerance"),
        ));
    }
    Ok(ScreenReport {
        unstable: minimum < -SCREEN_DISTANCE_TOLERANCE,
        minimum_distance: minimum,
        trial_composition,
    })
}

/// Screen a candidate liquid against a second liquid phase, ignoring a known coexisting phase.
pub(crate) fn screen_second_liquid(
    context: &ElectrolyteContext,
    x_liquid: &[f64],
    ln_phi_liquid: &[f64],
    known_phase: Option<&[f64]>,
) -> Result<()> {
    let report = screen_root(
        context,
        x_liquid,
        ln_phi_liquid,
        RootSide::Liquid,
        known_phase,
    )?;
    if report.unstable {
        return Err(AzothError::property_unavailable(
            "amine electrolyte",
            "a single liquid phase",
            format!(
                "a liquid-root tangent-plane trial is unstable at distance {}",
                report.minimum_distance
            ),
        ));
    }
    Ok(())
}

/// Screen a candidate aqueous phase against a vapour phase.
pub(crate) fn screen_vapor(
    context: &ElectrolyteContext,
    x_liquid: &[f64],
    ln_phi_liquid: &[f64],
) -> Result<ScreenReport> {
    screen_root(context, x_liquid, ln_phi_liquid, RootSide::Vapour, None)
}

/// The largest `|ln(x_g phi_g / (x_a phi_a))|` over molecular components present in both.
pub(crate) fn phase_log_fugacity_residual(
    x_gas: &[f64],
    ln_phi_gas: &[f64],
    x_aqueous: &[f64],
    ln_phi_aqueous: &[f64],
    ions: &[bool],
) -> f64 {
    let mut worst = 0.0_f64;
    for index in 0..x_gas.len() {
        if ions[index] || x_gas[index] <= 1.0e-30 || x_aqueous[index] <= 1.0e-30 {
            continue;
        }
        let ratio = (x_gas[index] * ln_phi_gas[index].exp())
            / (x_aqueous[index] * ln_phi_aqueous[index].exp());
        if ratio > 0.0 && ratio.is_finite() {
            worst = worst.max(ratio.ln().abs());
        }
    }
    worst
}

/// Element residual `max |A n - A feed|` over the non-charge rows.
pub(crate) fn element_residual(context: &ElectrolyteContext, moles: &[f64], feed: &[f64]) -> f64 {
    let matrix = context.a_matrix();
    let charge_row = matrix.len().saturating_sub(1);
    let mut worst = 0.0_f64;
    for row in matrix.iter().take(charge_row) {
        let now: f64 = row
            .iter()
            .zip(moles)
            .map(|(coefficient, moles)| coefficient * moles)
            .sum();
        let before: f64 = row
            .iter()
            .zip(feed)
            .map(|(coefficient, moles)| coefficient * moles)
            .sum();
        worst = worst.max((now - before).abs());
    }
    worst
}

pub(crate) fn charge_moles(context: &ElectrolyteContext, moles: &[f64]) -> f64 {
    context
        .charges()
        .iter()
        .zip(moles)
        .map(|(charge, amount)| charge * amount)
        .sum()
}

/// Weighted molar enthalpy of a set of phases at fixed `(T, P)`.
pub(crate) fn mixture_molar_enthalpy(
    context: &ElectrolyteContext,
    temperature: ThermodynamicTemperature,
    phases: &[(f64, &[f64], &PhaseState)],
) -> Result<f64> {
    let mut total_moles = 0.0_f64;
    let mut total_enthalpy = 0.0_f64;
    for (moles, composition, state) in phases {
        let molar = molar_enthalpy_entropy(
            context.mixture(),
            context.ideal_gas(),
            temperature,
            context.pressure(),
            composition,
            state.z,
        )?;
        total_moles += *moles;
        total_enthalpy += *moles * molar.h.value;
    }
    if total_moles <= 0.0 {
        return Err(AzothError::invalid_input(
            "phase_moles",
            "the phases carry no positive total moles",
        ));
    }
    Ok(total_enthalpy / total_moles)
}

/// Index of the named component in the context's slate.
pub(crate) fn component_index(context: &ElectrolyteContext, name: &str) -> Result<usize> {
    context
        .components()
        .iter()
        .position(|candidate| candidate == name)
        .ok_or_else(|| {
            AzothError::invalid_input("components", format!("the slate does not carry `{name}`"))
        })
}

/// `w = work + factor * delta`, refusing a step that leaves a species non-positive.
pub(crate) fn extrapolation_factor(previous: &[f64], delta: &[f64]) -> f64 {
    let mut dot = 0.0_f64;
    let mut norm = 0.0_f64;
    for (current, prior) in delta.iter().zip(previous) {
        dot += current * prior;
        norm += prior * prior;
    }
    if dot > 0.0 && dot < norm && norm > 0.0 {
        (norm / (norm - dot)).min(MAX_EXTRAPOLATION_FACTOR)
    } else {
        1.0
    }
}

/// Normalise a component amount vector that is already a state.
pub(crate) fn normalise_amounts(moles: &[f64]) -> Vec<f64> {
    let total: f64 = moles.iter().sum();
    moles.iter().map(|value| value / total).collect()
}
