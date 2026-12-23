//! Reactive phase stability as a constrained trial-plane stationarity solve.

use azoth_closure::{
    ClosureDeclaration, ClosureSystem, Equation, Residual, SolverOptions, SystemEvaluation,
    Variable, solve,
};
use azoth_core::{AzothError, Result};

use crate::electrolyte_contract::model::{ElectrolytePhaseState, PhaseKind};
use crate::electrolyte_contract::tp::{ContractFailure, ReactiveTpProblem, ReactiveTpState};

/// The TPD below which a trial phase proves instability.
pub const TPD_UNSTABLE_THRESHOLD: f64 = -1.0e-8;

/// One converged trial-phase stationary state.
#[derive(Debug, Clone, PartialEq)]
pub struct StabilityTrial {
    /// The trial phase type.
    pub phase: PhaseKind,
    /// The tangent-plane distance at the stationary composition.
    pub tpd: f64,
    /// Full-length trial composition, zero outside the admitted set.
    pub composition: Vec<f64>,
    /// The phase state at the trial composition.
    pub state: ElectrolytePhaseState,
    /// The closure certificate for the stationarity system.
    pub certificate: azoth_closure::ClosureCertificate,
    /// Solver iterations.
    pub iterations: usize,
}

/// The result of testing one trial-phase type from a set of seeds.
#[derive(Debug, Clone, PartialEq)]
pub struct StabilityReport {
    /// The trial phase type.
    pub phase: PhaseKind,
    /// The converged stationary trials, lowest TPD first.
    pub trials: Vec<StabilityTrial>,
    /// The lowest TPD found, absent when every seed failed.
    pub minimum_tpd: Option<f64>,
    /// Whether a negative trial proves instability.
    pub unstable: bool,
    /// The threshold used for `unstable`.
    pub threshold: f64,
    /// Seeds that did not converge or certify.
    pub failed_seeds: usize,
    /// The explicit-extension provenance record.
    pub provenance: azoth_closure::ExtensionProvenance,
}

impl StabilityReport {
    /// Whether the lowest trial was a negative distance.
    #[must_use]
    pub fn is_unstable(&self) -> bool {
        self.unstable
    }
}

fn admitted_components(problem: &ReactiveTpProblem<'_>, phase: PhaseKind) -> Result<Vec<usize>> {
    let mut list = Vec::new();
    for (index, component) in problem.components.iter().enumerate() {
        if problem.model.admits(phase, component)? {
            list.push(index);
        }
    }
    if list.is_empty() {
        return Err(AzothError::invalid_input(
            "phase",
            format!("the {} phase admits no component", phase.label()),
        ));
    }
    Ok(list)
}

fn trial_declaration(
    problem: &ReactiveTpProblem<'_>,
    phase: PhaseKind,
    admitted: &[usize],
) -> ClosureDeclaration {
    let mut variables = Vec::new();
    let mut equations = Vec::new();
    for component in admitted {
        variables.push(Variable {
            name: format!("ln_y_{}_{}", phase.label(), problem.components[*component]),
            unit: "1".to_string(),
            scale: 1.0,
            domain: None,
        });
        equations.push(Equation {
            name: format!(
                "mu_trial_{}_{}",
                phase.label(),
                problem.components[*component]
            ),
            unit: "1".to_string(),
            scale: 1.0,
        });
    }
    variables.push(Variable {
        name: format!("tpd_{}", phase.label()),
        unit: "1".to_string(),
        scale: 1.0,
        domain: None,
    });
    equations.push(Equation {
        name: format!("sum_y_{}", phase.label()),
        unit: "1".to_string(),
        scale: 1.0,
    });
    ClosureDeclaration {
        name: format!("reactive_stability[{}]", phase.label()),
        variables,
        parameters: Vec::new(),
        equations,
        inequalities: Vec::new(),
        declared_dof: 0,
        declared_redundant: Vec::new(),
        branch: None,
    }
}

struct TrialSystem<'p, 'm> {
    problem: &'p ReactiveTpProblem<'m>,
    phase: PhaseKind,
    admitted: &'p [usize],
    lambda: &'p [f64],
}

impl ClosureSystem for TrialSystem<'_, '_> {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> std::result::Result<SystemEvaluation, String> {
        let count = self.admitted.len();
        if x.len() != count + 1 {
            return Err(format!(
                "trial state has {} entries for {} unknowns",
                x.len(),
                count + 1
            ));
        }
        let mut amounts = Vec::with_capacity(count);
        for value in &x[..count] {
            if !value.is_finite() || *value > 700.0 {
                return Err(format!(
                    "trial log amount {value} is not finite or too large"
                ));
            }
            let amount = value.exp();
            if amount <= 0.0 {
                return Err(format!("trial log amount {value} underflowed"));
            }
            amounts.push(amount);
        }
        let total: f64 = amounts.iter().sum();
        if !(total.is_finite() && total > 0.0) {
            return Err("trial phase has no positive amount".to_string());
        }
        let mut composition = vec![0.0; self.problem.components.len()];
        for (position, component) in self.admitted.iter().enumerate() {
            composition[*component] = amounts[position] / total;
        }
        let state = self
            .problem
            .model
            .phase_state(
                self.phase,
                &self.problem.components,
                self.problem.temperature,
                self.problem.pressure,
                &composition,
            )
            .map_err(|error| error.to_string())?;
        let c = x[count];
        let elements = self.problem.element_names.len();
        let mut residuals = Vec::with_capacity(count + 1);
        for component in self.admitted {
            let fraction = composition[*component];
            let mu = self.problem.g0[*component] + fraction.ln() + state.ln_phi[*component];
            let projected: f64 = (0..elements)
                .map(|element| self.problem.a_matrix[element][*component] * self.lambda[element])
                .sum();
            residuals.push(Residual {
                value: mu - projected - c,
                unit: "1".to_string(),
            });
        }
        residuals.push(Residual {
            value: total - 1.0,
            unit: "1".to_string(),
        });
        Ok(SystemEvaluation {
            residuals,
            jacobian: None,
            inequalities: Vec::new(),
        })
    }
}

/// Solve one trial phase from a seed composition.
///
/// # Errors
/// A [`ContractFailure`] if the seed, model evaluation, solve or audit refuses.
pub fn trial_from_seed(
    problem: &ReactiveTpProblem<'_>,
    state: &ReactiveTpState,
    phase: PhaseKind,
    seed: &[f64],
    options: &SolverOptions,
) -> std::result::Result<StabilityTrial, ContractFailure> {
    if seed.len() != problem.components.len() {
        return Err(ContractFailure {
            message: format!(
                "trial seed has {} entries for {} components",
                seed.len(),
                problem.components.len()
            ),
            solve: None,
        });
    }
    let admitted = admitted_components(problem, phase).map_err(|error| ContractFailure {
        message: error.to_string(),
        solve: None,
    })?;
    let count = admitted.len();
    let mut fractions: Vec<f64> = admitted
        .iter()
        .map(|component| seed[*component].max(1.0e-30))
        .collect();
    let total: f64 = fractions.iter().sum();
    for value in &mut fractions {
        *value /= total;
    }
    let mut composition = vec![0.0; problem.components.len()];
    for (position, component) in admitted.iter().enumerate() {
        composition[*component] = fractions[position];
    }
    let phase_state = problem
        .model
        .phase_state(
            phase,
            &problem.components,
            problem.temperature,
            problem.pressure,
            &composition,
        )
        .map_err(|error| ContractFailure {
            message: error.to_string(),
            solve: None,
        })?;
    let elements = problem.element_names.len();
    let mut tpd = 0.0;
    for (position, component) in admitted.iter().enumerate() {
        let mu = problem.g0[*component] + fractions[position].ln() + phase_state.ln_phi[*component];
        let projected: f64 = (0..elements)
            .map(|element| {
                problem.a_matrix[element][*component] * state.element_potentials[element]
            })
            .sum();
        tpd += fractions[position] * (mu - projected);
    }
    let mut x: Vec<f64> = fractions.iter().map(|value| value.ln()).collect();
    x.push(tpd);
    let declaration = trial_declaration(problem, phase, &admitted);
    let mut system = TrialSystem {
        problem,
        phase,
        admitted: &admitted,
        lambda: &state.element_potentials,
    };
    let solved = solve(&declaration, &mut system, &x, &[], options)?;
    let final_x = &solved.x;
    let values: Vec<f64> = final_x[..count].iter().map(|value| value.exp()).collect();
    let final_total: f64 = values.iter().sum();
    let mut final_composition = vec![0.0; problem.components.len()];
    for (position, component) in admitted.iter().enumerate() {
        final_composition[*component] = values[position] / final_total;
    }
    let final_state = problem
        .model
        .phase_state(
            phase,
            &problem.components,
            problem.temperature,
            problem.pressure,
            &final_composition,
        )
        .map_err(|error| ContractFailure {
            message: error.to_string(),
            solve: None,
        })?;
    Ok(StabilityTrial {
        phase,
        tpd: final_x[count],
        composition: final_composition,
        state: final_state,
        certificate: solved.certificate.clone(),
        iterations: solved.iterations,
    })
}

fn default_seeds(
    problem: &ReactiveTpProblem<'_>,
    state: &ReactiveTpState,
    phase: PhaseKind,
    admitted: &[usize],
) -> Vec<Vec<f64>> {
    let mut seeds = Vec::new();
    if let Some(row) = state.phases.iter().find(|row| row.kind == phase) {
        seeds.push(row.composition.clone());
    }
    let feed: f64 = problem.feed_moles.iter().sum();
    seeds.push(
        problem
            .feed_moles
            .iter()
            .map(|amount| amount.max(1.0e-30) / feed.max(1.0e-30))
            .collect(),
    );
    let uniform = 1.0 / admitted.len() as f64;
    let mut flat = vec![0.0; problem.components.len()];
    for component in admitted {
        flat[*component] = uniform;
    }
    seeds.push(flat);
    for component in admitted {
        let mut pure = vec![1.0e-12; problem.components.len()];
        pure[*component] = 1.0;
        let total: f64 = pure.iter().sum();
        seeds.push(pure.into_iter().map(|value| value / total).collect());
    }
    seeds
}

/// Test one trial phase type from the supplied seeds, or from generated default seeds.
///
/// A negative stationary distance is proof that the reported state is not stable with
/// respect to that trial phase. A non-negative minimum is reported as stable **for the
/// tested seeds and phase model**, not as a global proof.
///
/// # Errors
/// A [`ContractFailure`] if no seed produced a certified stationary trial.
pub fn reactive_stability(
    problem: &ReactiveTpProblem<'_>,
    state: &ReactiveTpState,
    phase: PhaseKind,
    seeds: Option<&[Vec<f64>]>,
    options: &SolverOptions,
) -> std::result::Result<StabilityReport, ContractFailure> {
    let admitted = admitted_components(problem, phase).map_err(|error| ContractFailure {
        message: error.to_string(),
        solve: None,
    })?;
    let generated;
    let candidates: &[Vec<f64>] = match seeds {
        Some(provided) => provided,
        None => {
            generated = default_seeds(problem, state, phase, &admitted);
            &generated
        }
    };
    let mut trials = Vec::new();
    let mut failed_seeds = 0;
    for seed in candidates {
        match trial_from_seed(problem, state, phase, seed, options) {
            Ok(trial) => trials.push(trial),
            Err(_) => failed_seeds += 1,
        }
    }
    if trials.is_empty() {
        return Err(ContractFailure {
            message: format!(
                "no seed produced a certified stationary trial for the {} phase",
                phase.label()
            ),
            solve: None,
        });
    }
    trials.sort_by(|left, right| {
        left.tpd
            .partial_cmp(&right.tpd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let minimum = trials[0].tpd;
    Ok(StabilityReport {
        phase,
        trials,
        minimum_tpd: Some(minimum),
        unstable: minimum < TPD_UNSTABLE_THRESHOLD,
        threshold: TPD_UNSTABLE_THRESHOLD,
        failed_seeds,
        provenance: crate::electrolyte_contract::provenance::electrolyte_contract_provenance(),
    })
}
