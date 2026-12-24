//! Parameter continuation and implicit solution sensitivity.

use std::fmt;

use crate::declaration::ClosureDeclaration;
use crate::linalg::solve_linear;
use crate::solver::{
    ClosureSystem, SolveError, SolveErrorKind, SolvedState, SolverOptions,
    finite_difference_jacobian, scaled_system, solve,
};

/// Continuation controls.
#[derive(Debug, Clone, PartialEq)]
pub struct ContinuationOptions {
    /// How each continuation step is solved and certified.
    pub solver: SolverOptions,
    /// Step magnitude in the continuation parameter's declared unit.
    pub step: f64,
    /// Maximum number of steps before the trace is abandoned.
    pub max_steps: usize,
    /// Smallest scaled singular value that still counts as a regular point.
    ///
    /// The value is in scaled variable space, so it is dimensionless. A step landing below
    /// it is reported as a fold rather than continuing across it.
    pub fold_singular_value: f64,
}

impl Default for ContinuationOptions {
    fn default() -> Self {
        Self {
            solver: SolverOptions::default(),
            step: 0.1,
            max_steps: 1000,
            fold_singular_value: 1.0e-4,
        }
    }
}

/// Why a continuation stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinuationFailureKind {
    /// The declaration or inputs are malformed.
    InvalidInput,
    /// A step could not be solved or certified.
    SolveFailed,
    /// A step reached a fold or other singular point.
    Fold,
    /// The step allowance ran out.
    StepLimit,
}

/// A continuation that did not reach its target.
#[derive(Debug, Clone, PartialEq)]
pub struct ContinuationFailure {
    /// The machine-readable kind.
    pub kind: ContinuationFailureKind,
    /// The explanation a person reads.
    pub message: String,
    /// The parameters at which the failure occurred.
    pub parameters: Vec<f64>,
    /// The last certified state before the failure, where there was one.
    pub last: Option<Box<SolvedState>>,
    /// The solve failure, where a step failed to solve.
    pub error: Option<Box<SolveError>>,
}

impl fmt::Display for ContinuationFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for ContinuationFailure {}

fn continuation_error(
    kind: ContinuationFailureKind,
    message: String,
    parameters: Vec<f64>,
    last: Option<SolvedState>,
    error: Option<SolveError>,
) -> ContinuationFailure {
    ContinuationFailure {
        kind,
        message,
        parameters,
        last: last.map(Box::new),
        error: error.map(Box::new),
    }
}

fn active_indices(active: &[bool]) -> Vec<usize> {
    active
        .iter()
        .enumerate()
        .filter_map(|(index, is_active)| is_active.then_some(index))
        .collect()
}

fn smallest_singular(state: &SolvedState) -> f64 {
    state
        .certificate
        .diagnostics
        .singular_values
        .last()
        .copied()
        .unwrap_or(0.0)
}

/// Trace a certified solution as one parameter changes.
///
/// The parameter moves from its value in `start_parameters` to `target` in steps of at
/// most [`ContinuationOptions::step`]. Each step is solved from the previous certifying
/// state and the previous active set. A solve that fails with a free direction, or a
/// certified point whose scaled Jacobian is below the fold threshold, stops the trace as
/// [`ContinuationFailureKind::Fold`]; the trace is never continued across it.
///
/// # Errors
/// A [`ContinuationFailure`] naming the step, the last certified state and whether the
/// stop was a fold.
pub fn continue_parameter(
    declaration: &ClosureDeclaration,
    system: &mut dyn ClosureSystem,
    initial_x: &[f64],
    start_parameters: &[f64],
    parameter_index: usize,
    target: f64,
    options: &ContinuationOptions,
) -> Result<Vec<SolvedState>, ContinuationFailure> {
    if parameter_index >= declaration.parameters.len()
        || start_parameters.len() != declaration.parameters.len()
    {
        return Err(continuation_error(
            ContinuationFailureKind::InvalidInput,
            format!(
                "parameter index {parameter_index} is outside {} parameters, or the value count disagrees",
                declaration.parameters.len()
            ),
            start_parameters.to_vec(),
            None,
            None,
        ));
    }
    if !options.step.is_finite() || options.step <= 0.0 {
        return Err(continuation_error(
            ContinuationFailureKind::InvalidInput,
            format!(
                "continuation step {} is not a positive finite number",
                options.step
            ),
            start_parameters.to_vec(),
            None,
            None,
        ));
    }
    if !target.is_finite() || !start_parameters[parameter_index].is_finite() {
        return Err(continuation_error(
            ContinuationFailureKind::InvalidInput,
            "continuation target and start parameter must be finite".to_string(),
            start_parameters.to_vec(),
            None,
            None,
        ));
    }

    let start = solve(
        declaration,
        system,
        initial_x,
        start_parameters,
        &options.solver,
    );
    let mut current = match start {
        Ok(state) => state,
        Err(failure) => {
            return Err(continuation_error(
                ContinuationFailureKind::SolveFailed,
                failure.message.clone(),
                start_parameters.to_vec(),
                None,
                Some(failure),
            ));
        }
    };
    if smallest_singular(&current) <= options.fold_singular_value {
        return Err(continuation_error(
            ContinuationFailureKind::Fold,
            format!(
                "the start state has scaled singular value {} at or below the fold threshold {}",
                smallest_singular(&current),
                options.fold_singular_value
            ),
            current.parameters.clone(),
            Some(current),
            None,
        ));
    }
    let mut states = vec![current.clone()];
    let start_value = start_parameters[parameter_index];
    if target == start_value {
        return Ok(states);
    }
    let direction = if target > start_value { 1.0 } else { -1.0 };

    for _ in 0..options.max_steps {
        let remaining = (target - current.parameters[parameter_index]).abs();
        if remaining == 0.0 {
            return Ok(states);
        }
        let final_step = remaining <= options.step;
        let mut parameters = current.parameters.clone();
        parameters[parameter_index] = if final_step {
            target
        } else {
            current.parameters[parameter_index] + direction * options.step
        };
        let mut step_options = options.solver.clone();
        step_options.initial_active = active_indices(&current.active);
        match solve(declaration, system, &current.x, &parameters, &step_options) {
            Ok(state) => {
                let singular = smallest_singular(&state);
                if singular <= options.fold_singular_value {
                    return Err(continuation_error(
                        ContinuationFailureKind::Fold,
                        format!(
                            "the solution at the fold has scaled singular value {singular}, at or below {}",
                            options.fold_singular_value
                        ),
                        parameters,
                        Some(state),
                        None,
                    ));
                }
                states.push(state.clone());
                current = state;
                if final_step {
                    return Ok(states);
                }
            }
            Err(failure) => {
                let fold = is_fold(&failure);
                return Err(continuation_error(
                    if fold {
                        ContinuationFailureKind::Fold
                    } else {
                        ContinuationFailureKind::SolveFailed
                    },
                    failure.message.clone(),
                    parameters,
                    Some(current),
                    Some(failure),
                ));
            }
        }
    }
    Err(continuation_error(
        ContinuationFailureKind::StepLimit,
        format!(
            "continuation did not reach {target} in {} steps",
            options.max_steps
        ),
        current.parameters.clone(),
        Some(current),
        None,
    ))
}

fn is_fold(failure: &SolveError) -> bool {
    failure.refusal.as_ref().is_some_and(|refusal| {
        refusal.code == crate::audit::RefusalCode::DegreeOfFreedomMismatch
            && refusal
                .diagnostics
                .as_ref()
                .is_some_and(|diagnostics| diagnostics.dof > 0)
    })
}

/// The derivative of the certified state with respect to every declared parameter.
///
/// The result is an `n x q` matrix in the variables' and parameters' declared units. It
/// uses the implicit function theorem on the scaled equality-plus-active system, with the
/// parameter derivative being formed by central differences around the certified state. A
/// singular system is refused.
///
/// # Errors
/// A [`SolveError`] if the system cannot be re-evaluated, a Jacobian is malformed, or the
/// linear system is singular.
pub fn sensitivity(
    declaration: &ClosureDeclaration,
    system: &mut dyn ClosureSystem,
    solved: &SolvedState,
) -> Result<Vec<Vec<f64>>, SolveError> {
    let variables = declaration.variables.len();
    let parameters = declaration.parameters.len();
    let active = active_indices(&solved.active);
    let evaluation = system
        .evaluate(&solved.x, &solved.parameters, &solved.active)
        .map_err(|message| SolveError {
            kind: SolveErrorKind::SystemFailure,
            message,
            refusal: None,
            iterations: 0,
        })?;
    if evaluation.residuals.len() != declaration.equations.len() {
        return Err(SolveError {
            kind: SolveErrorKind::SystemFailure,
            message: format!(
                "the system returned {} residuals for {} equations",
                evaluation.residuals.len(),
                declaration.equations.len()
            ),
            refusal: None,
            iterations: 0,
        });
    }
    let jacobian = match &evaluation.jacobian {
        Some(jacobian) => jacobian.clone(),
        None => finite_difference_jacobian(
            declaration,
            system,
            &solved.x,
            &solved.parameters,
            &solved.active,
        )?,
    };
    let (_, matrix) = scaled_system(declaration, &evaluation, &jacobian, &solved.active)?;
    let rows = matrix.len();
    if rows == 0 || variables == 0 {
        return Err(SolveError {
            kind: SolveErrorKind::InvalidInput,
            message: "sensitivity needs a declared system with variables and equations".to_string(),
            refusal: None,
            iterations: 0,
        });
    }
    let mut normal = vec![vec![0.0; variables]; variables];
    for row in &matrix {
        for left in 0..variables {
            for right in 0..variables {
                normal[left][right] += row[left] * row[right];
            }
        }
    }
    let mut result = vec![vec![0.0; parameters]; variables];
    for parameter in 0..parameters {
        let scale = declaration.parameters[parameter].scale;
        let step = 1.0e-6 * scale;
        let mut plus = solved.parameters.clone();
        let mut minus = solved.parameters.clone();
        plus[parameter] += step;
        minus[parameter] -= step;
        let plus_eval = system
            .evaluate(&solved.x, &plus, &solved.active)
            .map_err(|message| SolveError {
                kind: SolveErrorKind::SystemFailure,
                message,
                refusal: None,
                iterations: 0,
            })?;
        let minus_eval = system
            .evaluate(&solved.x, &minus, &solved.active)
            .map_err(|message| SolveError {
                kind: SolveErrorKind::SystemFailure,
                message,
                refusal: None,
                iterations: 0,
            })?;
        if plus_eval.residuals.len() != declaration.equations.len()
            || minus_eval.residuals.len() != declaration.equations.len()
            || plus_eval.inequalities.len() != declaration.inequalities.len()
            || minus_eval.inequalities.len() != declaration.inequalities.len()
        {
            return Err(SolveError {
                kind: SolveErrorKind::SystemFailure,
                message: "a parameter perturbation changed the system shape".to_string(),
                refusal: None,
                iterations: 0,
            });
        }
        let mut derivative = Vec::with_capacity(rows);
        for (index, equation) in declaration.equations.iter().enumerate() {
            let value = (plus_eval.residuals[index].value - minus_eval.residuals[index].value)
                / (2.0 * step);
            derivative.push(value * scale / equation.scale);
        }
        for index in &active {
            let inequality = &declaration.inequalities[*index];
            let value = (plus_eval.inequalities[*index].value
                - minus_eval.inequalities[*index].value)
                / (2.0 * step);
            derivative.push(value * scale / inequality.scale);
        }
        let mut rhs = vec![0.0; variables];
        for (row, values) in matrix.iter().enumerate() {
            for (left, value) in values.iter().enumerate() {
                rhs[left] -= value * derivative[row];
            }
        }
        let scaled_solution = solve_linear(&normal, &rhs).ok_or_else(|| SolveError {
            kind: SolveErrorKind::Refused,
            message: format!(
                "the scaled Jacobian is singular; parameter {parameter} has no implicit derivative"
            ),
            refusal: None,
            iterations: 0,
        })?;
        for (row, value) in scaled_solution.iter().enumerate() {
            result[row][parameter] = value * declaration.variables[row].scale / scale;
        }
    }
    Ok(result)
}
