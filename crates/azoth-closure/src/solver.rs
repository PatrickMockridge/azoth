//! The damped Newton solver and active-set loop over a closure declaration.

use std::fmt;

use crate::audit::{
    AuditOptions, ClosureCertificate, ClosureRefusal, Evaluation, InequalityState, Residual,
    Termination, certify, validate_declaration,
};
use crate::declaration::ClosureDeclaration;
use crate::linalg::solve_linear;

/// One evaluation of a closure system at a state, a parameter vector and an active set.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemEvaluation {
    /// Equality residuals, in the unit each equation declares.
    pub residuals: Vec<Residual>,
    /// `dF_i/dx_j`, or `None` when the solver is to form it by finite differences.
    pub jacobian: Option<Vec<Vec<f64>>>,
    /// Every declared inequality, with its gradient and multiplier.
    pub inequalities: Vec<InequalityState>,
}

/// A model the closure solver can evaluate.
pub trait ClosureSystem {
    /// Evaluate the residuals, Jacobian (if analytic) and inequalities at `x`.
    ///
    /// `parameters` holds the values of the declaration's parameters in their declared
    /// units; `active` selects the inequalities that are equality constraints this pass.
    ///
    /// # Errors
    /// A message describing a model failure; the solver reports it as a system failure
    /// and does not certify a state.
    fn evaluate(
        &mut self,
        x: &[f64],
        parameters: &[f64],
        active: &[bool],
    ) -> Result<SystemEvaluation, String>;
}

/// Solver and audit controls.
#[derive(Debug, Clone, PartialEq)]
pub struct SolverOptions {
    /// The tolerances the final audit applies.
    pub audit: AuditOptions,
    /// Newton iterations for one active-set pass.
    pub max_iterations: usize,
    /// Active-set changes before the solve is abandoned.
    pub max_active_changes: usize,
    /// Starting Levenberg-Marquardt damping.
    pub damping_initial: f64,
    /// Largest damping tried before a step is declared impossible.
    pub damping_max: f64,
    /// The inequalities that start active.
    pub initial_active: Vec<usize>,
}

impl Default for SolverOptions {
    fn default() -> Self {
        Self {
            audit: AuditOptions::default(),
            max_iterations: 100,
            max_active_changes: 20,
            damping_initial: 1.0e-6,
            damping_max: 1.0e12,
            initial_active: Vec::new(),
        }
    }
}

/// A certified state returned by the solver.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedState {
    /// The state in the variables' declared units.
    pub x: Vec<f64>,
    /// The parameters the state was solved at.
    pub parameters: Vec<f64>,
    /// The active inequalities at the certified state.
    pub active: Vec<bool>,
    /// The certificate from the audit.
    pub certificate: ClosureCertificate,
    /// Newton iterations spent across all active-set passes.
    pub iterations: usize,
}

/// What kind of solve failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveErrorKind {
    /// The declaration or inputs are malformed.
    InvalidInput,
    /// The model returned a failure.
    SystemFailure,
    /// Newton did not reach the residual tolerance.
    NotConverged,
    /// The final audit refused the state.
    Refused,
    /// The active-set loop did not settle.
    ActiveSetExhausted,
}

/// A failed solve, with any audit refusal it reached.
#[derive(Debug, Clone, PartialEq)]
pub struct SolveError {
    /// The machine-readable kind.
    pub kind: SolveErrorKind,
    /// The explanation a person reads.
    pub message: String,
    /// The audit refusal, when the solve reached the audit.
    pub refusal: Option<ClosureRefusal>,
    /// Newton iterations spent before stopping.
    pub iterations: usize,
}

impl fmt::Display for SolveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for SolveError {}

fn error(kind: SolveErrorKind, message: String, iterations: usize) -> SolveError {
    SolveError {
        kind,
        message,
        refusal: None,
        iterations,
    }
}

fn scaled_jacobian(
    declaration: &ClosureDeclaration,
    evaluation: &SystemEvaluation,
    jacobian: &[Vec<f64>],
) -> Result<Vec<Vec<f64>>, SolveError> {
    let equations = declaration.equations.len();
    let variables = declaration.variables.len();
    if jacobian.len() != equations {
        return Err(error(
            SolveErrorKind::SystemFailure,
            format!(
                "the system returned {} Jacobian rows for {equations} equations",
                jacobian.len()
            ),
            0,
        ));
    }
    let mut rows = Vec::with_capacity(equations);
    for (row, values) in jacobian.iter().enumerate() {
        if values.len() != variables {
            return Err(error(
                SolveErrorKind::SystemFailure,
                format!(
                    "Jacobian row {row} has {} entries for {variables} variables",
                    values.len()
                ),
                0,
            ));
        }
        let equation = &declaration.equations[row];
        rows.push(
            values
                .iter()
                .zip(&declaration.variables)
                .map(|(value, variable)| value * variable.scale / equation.scale)
                .collect(),
        );
    }
    if evaluation.inequalities.len() != declaration.inequalities.len() {
        return Err(error(
            SolveErrorKind::SystemFailure,
            format!(
                "the system returned {} inequality states for {} declared inequalities",
                evaluation.inequalities.len(),
                declaration.inequalities.len()
            ),
            0,
        ));
    }
    Ok(rows)
}

pub(crate) fn scaled_system(
    declaration: &ClosureDeclaration,
    evaluation: &SystemEvaluation,
    jacobian: &[Vec<f64>],
    active: &[bool],
) -> Result<(Vec<f64>, Vec<Vec<f64>>), SolveError> {
    if evaluation.residuals.len() != declaration.equations.len() {
        return Err(error(
            SolveErrorKind::SystemFailure,
            format!(
                "the system returned {} residuals for {} equations",
                evaluation.residuals.len(),
                declaration.equations.len()
            ),
            0,
        ));
    }
    let rows = scaled_jacobian(declaration, evaluation, jacobian)?;
    let mut residuals = Vec::with_capacity(evaluation.residuals.len() + active.len());
    let mut matrix = rows;
    for (index, equation) in declaration.equations.iter().enumerate() {
        residuals.push(evaluation.residuals[index].value / equation.scale);
    }
    for (index, inequality) in declaration.inequalities.iter().enumerate() {
        if !active[index] {
            continue;
        }
        let state = &evaluation.inequalities[index];
        residuals.push(state.value / inequality.scale);
        matrix.push(
            state
                .gradient
                .iter()
                .zip(&declaration.variables)
                .map(|(value, variable)| value * variable.scale / inequality.scale)
                .collect(),
        );
    }
    Ok((residuals, matrix))
}

fn max_abs(values: &[f64]) -> f64 {
    values
        .iter()
        .fold(0.0_f64, |worst, value| worst.max(value.abs()))
}

pub(crate) fn finite_difference_jacobian(
    declaration: &ClosureDeclaration,
    system: &mut dyn ClosureSystem,
    x: &[f64],
    parameters: &[f64],
    active: &[bool],
) -> Result<Vec<Vec<f64>>, SolveError> {
    let equations = declaration.equations.len();
    let variables = declaration.variables.len();
    let mut jacobian = vec![vec![0.0; variables]; equations];
    for column in 0..variables {
        let step = 1.0e-6 * declaration.variables[column].scale;
        let mut plus = x.to_vec();
        let mut minus = x.to_vec();
        plus[column] += step;
        minus[column] -= step;
        let plus_eval = system
            .evaluate(&plus, parameters, active)
            .map_err(|message| error(SolveErrorKind::SystemFailure, message, 0))?;
        let minus_eval = system
            .evaluate(&minus, parameters, active)
            .map_err(|message| error(SolveErrorKind::SystemFailure, message, 0))?;
        if plus_eval.residuals.len() != equations || minus_eval.residuals.len() != equations {
            return Err(error(
                SolveErrorKind::SystemFailure,
                "a finite-difference perturbation changed the residual count".to_string(),
                0,
            ));
        }
        for (row, (plus_residual, minus_residual)) in plus_eval
            .residuals
            .iter()
            .zip(&minus_eval.residuals)
            .enumerate()
        {
            jacobian[row][column] = (plus_residual.value - minus_residual.value) / (2.0 * step);
        }
    }
    Ok(jacobian)
}

fn normal_step(jacobian: &[Vec<f64>], residuals: &[f64], damping: f64) -> Option<Vec<f64>> {
    let variables = jacobian.first().map_or(0, Vec::len);
    if variables == 0 {
        return None;
    }
    let mut normal = vec![vec![0.0; variables]; variables];
    let mut rhs = vec![0.0; variables];
    for (row, values) in jacobian.iter().enumerate() {
        for left in 0..variables {
            rhs[left] -= values[left] * residuals[row];
            for right in 0..variables {
                normal[left][right] += values[left] * values[right];
            }
        }
    }
    for (index, row) in normal.iter_mut().enumerate() {
        row[index] += damping;
    }
    let step = solve_linear(&normal, &rhs)?;
    step.iter().all(|value| value.is_finite()).then_some(step)
}

fn newton(
    declaration: &ClosureDeclaration,
    system: &mut dyn ClosureSystem,
    x: &mut [f64],
    parameters: &[f64],
    active: &[bool],
    options: &SolverOptions,
) -> Result<(SystemEvaluation, Vec<Vec<f64>>, usize), SolveError> {
    let mut damping = options.damping_initial;
    for iteration in 0..=options.max_iterations {
        let evaluation = system
            .evaluate(x, parameters, active)
            .map_err(|message| error(SolveErrorKind::SystemFailure, message, iteration))?;
        let jacobian = match &evaluation.jacobian {
            Some(jacobian) => jacobian.clone(),
            None => finite_difference_jacobian(declaration, system, x, parameters, active)
                .map_err(|mut failure| {
                    failure.iterations = iteration;
                    failure
                })?,
        };
        let (residuals, matrix) = scaled_system(declaration, &evaluation, &jacobian, active)
            .map_err(|mut failure| {
                failure.iterations = iteration;
                failure
            })?;
        let residual = max_abs(&residuals);
        if residual <= options.audit.residual_tolerance {
            return Ok((evaluation, jacobian, iteration));
        }
        if iteration == options.max_iterations {
            return Err(error(
                SolveErrorKind::NotConverged,
                format!(
                    "Newton reached its iteration limit with scaled residual {residual}, above {}",
                    options.audit.residual_tolerance
                ),
                iteration,
            ));
        }
        let merit = residuals.iter().map(|value| value * value).sum::<f64>();
        let mut accepted = false;
        while damping <= options.damping_max {
            if let Some(step) = normal_step(&matrix, &residuals, damping) {
                let mut candidate = x.to_vec();
                for (index, value) in candidate.iter_mut().enumerate() {
                    *value += step[index] * declaration.variables[index].scale;
                }
                let candidate_eval = system
                    .evaluate(&candidate, parameters, active)
                    .map_err(|message| error(SolveErrorKind::SystemFailure, message, iteration))?;
                let candidate_jacobian = match &candidate_eval.jacobian {
                    Some(jacobian) => jacobian.clone(),
                    None => finite_difference_jacobian(
                        declaration,
                        system,
                        &candidate,
                        parameters,
                        active,
                    )
                    .map_err(|mut failure| {
                        failure.iterations = iteration;
                        failure
                    })?,
                };
                let (candidate_residuals, _) =
                    scaled_system(declaration, &candidate_eval, &candidate_jacobian, active)
                        .map_err(|mut failure| {
                            failure.iterations = iteration;
                            failure
                        })?;
                let candidate_merit = candidate_residuals
                    .iter()
                    .map(|value| value * value)
                    .sum::<f64>();
                if candidate_merit < merit
                    || max_abs(&candidate_residuals) <= options.audit.residual_tolerance
                {
                    x.copy_from_slice(&candidate);
                    damping = (damping * 0.3).max(1.0e-12);
                    accepted = true;
                    break;
                }
            }
            damping *= 10.0;
        }
        if !accepted {
            return Err(error(
                SolveErrorKind::NotConverged,
                format!(
                    "no damped step reduced the scaled residual from {residual} within damping {}",
                    options.damping_max
                ),
                iteration,
            ));
        }
    }
    // claim-ok: newton_solves_a_nonlinear_square_system
    unreachable!("the iteration loop returns or errors on its last pass")
}

fn active_update(
    declaration: &ClosureDeclaration,
    evaluation: &SystemEvaluation,
    active: &[bool],
    tolerance: f64,
) -> Option<usize> {
    let mut to_add: Option<(usize, f64)> = None;
    let mut to_remove: Option<(usize, f64)> = None;
    for (index, inequality) in declaration.inequalities.iter().enumerate() {
        let state = &evaluation.inequalities[index];
        let scaled = state.value / inequality.scale;
        if active[index] {
            if let Some((_, current)) = to_remove {
                if state.multiplier < current {
                    to_remove = Some((index, state.multiplier));
                }
            } else if state.multiplier <= 0.0 {
                to_remove = Some((index, state.multiplier));
            }
        } else if scaled > tolerance {
            if let Some((_, current)) = to_add {
                if scaled > current {
                    to_add = Some((index, scaled));
                }
            } else {
                to_add = Some((index, scaled));
            }
        }
    }
    to_add
        .map(|(index, _)| index)
        .or_else(|| to_remove.map(|(index, _)| index))
}

/// Solve a closure calculation from an initial state.
///
/// The Newton loop works in the declaration's scaled variables and residuals. After a pass
/// converges, the active set is updated once: a violated inactive inequality is added, or
/// an active inequality with a non-positive multiplier is released. The final state is
/// certified by [`crate::audit::certify`]; convergence alone does not certify it.
///
/// # Errors
/// A [`SolveError`] for a malformed declaration, a model failure, a non-converged Newton
/// pass, an unsettled active set or an audit refusal.
pub fn solve(
    declaration: &ClosureDeclaration,
    system: &mut dyn ClosureSystem,
    initial: &[f64],
    parameters: &[f64],
    options: &SolverOptions,
) -> Result<SolvedState, SolveError> {
    validate_declaration(declaration).map_err(|refusal| SolveError {
        kind: SolveErrorKind::InvalidInput,
        message: refusal.message.clone(),
        refusal: Some(refusal),
        iterations: 0,
    })?;
    if initial.len() != declaration.variables.len() {
        return Err(error(
            SolveErrorKind::InvalidInput,
            format!(
                "initial state has {} entries for {} variables",
                initial.len(),
                declaration.variables.len()
            ),
            0,
        ));
    }
    if parameters.len() != declaration.parameters.len() {
        return Err(error(
            SolveErrorKind::InvalidInput,
            format!(
                "{} parameter values for {} declared parameters",
                parameters.len(),
                declaration.parameters.len()
            ),
            0,
        ));
    }
    let mut active = vec![false; declaration.inequalities.len()];
    for index in &options.initial_active {
        if *index >= active.len() {
            return Err(error(
                SolveErrorKind::InvalidInput,
                format!(
                    "initial active index {index} is outside {} inequalities",
                    active.len()
                ),
                0,
            ));
        }
        active[*index] = true;
    }
    let mut x = initial.to_vec();
    let mut iterations = 0;
    for _ in 0..=options.max_active_changes {
        let (evaluation, jacobian, spent) =
            newton(declaration, system, &mut x, parameters, &active, options)?;
        iterations += spent;
        let final_evaluation = Evaluation {
            x: x.clone(),
            residuals: evaluation.residuals.clone(),
            jacobian,
            inequalities: evaluation.inequalities.clone(),
            termination: Termination::Converged,
            branch: declaration.branch.clone(),
        };
        match certify(declaration, &final_evaluation, &options.audit) {
            Ok(certificate) => {
                return Ok(SolvedState {
                    x,
                    parameters: parameters.to_vec(),
                    active,
                    certificate,
                    iterations,
                });
            }
            Err(refusal) => {
                let Some(index) = active_update(
                    declaration,
                    &evaluation,
                    &active,
                    options.audit.residual_tolerance,
                ) else {
                    return Err(SolveError {
                        kind: SolveErrorKind::Refused,
                        message: refusal.message.clone(),
                        refusal: Some(refusal),
                        iterations,
                    });
                };
                active[index] = !active[index];
            }
        }
    }
    Err(error(
        SolveErrorKind::ActiveSetExhausted,
        format!(
            "the active set did not settle in {} changes",
            options.max_active_changes
        ),
        iterations,
    ))
}
