//! Solver, continuation and sensitivity fixtures.

use azoth_closure::{
    ClosureDeclaration, ClosureSystem, ContinuationFailureKind, ContinuationOptions, Equation,
    Inequality, InequalityState, Parameter, Residual, SolveErrorKind, SolverOptions,
    SystemEvaluation, Variable, continue_parameter, sensitivity, solve,
};

fn variable(name: &str) -> Variable {
    Variable {
        name: name.to_string(),
        unit: "1".to_string(),
        scale: 1.0,
        domain: None,
    }
}

fn equation(name: &str) -> Equation {
    Equation {
        name: name.to_string(),
        unit: "1".to_string(),
        scale: 1.0,
    }
}

fn parameter(name: &str) -> Parameter {
    Parameter {
        name: name.to_string(),
        unit: "1".to_string(),
        scale: 1.0,
    }
}

fn declaration(variables: usize, parameters: usize, equations: usize) -> ClosureDeclaration {
    ClosureDeclaration {
        name: "solver-fixture".to_string(),
        variables: (0..variables)
            .map(|index| variable(&format!("x{index}")))
            .collect(),
        parameters: (0..parameters)
            .map(|index| parameter(&format!("p{index}")))
            .collect(),
        equations: (0..equations)
            .map(|index| equation(&format!("F{index}")))
            .collect(),
        inequalities: Vec::new(),
        declared_dof: 0,
        declared_redundant: Vec::new(),
        branch: None,
    }
}

fn residual(value: f64) -> Residual {
    Residual {
        value,
        unit: "1".to_string(),
    }
}

struct Nonlinear;

impl ClosureSystem for Nonlinear {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![
                residual(x[0] * x[0] + x[1] * x[1] - 1.0),
                residual(x[0] - x[1]),
            ],
            jacobian: Some(vec![vec![2.0 * x[0], 2.0 * x[1]], vec![1.0, -1.0]]),
            inequalities: Vec::new(),
        })
    }
}

struct TwoRoots;

impl ClosureSystem for TwoRoots {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![residual(x[0] * x[0] - 1.0)],
            jacobian: Some(vec![vec![2.0 * x[0]]]),
            inequalities: Vec::new(),
        })
    }
}

struct FiniteDifferenceRoot;

impl ClosureSystem for FiniteDifferenceRoot {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![residual(x[0] * x[0] - 2.0)],
            jacobian: None,
            inequalities: Vec::new(),
        })
    }
}

struct ActiveBound;

impl ClosureSystem for ActiveBound {
    fn evaluate(
        &mut self,
        x: &[f64],
        _parameters: &[f64],
        active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        let is_active = active[0];
        Ok(SystemEvaluation {
            residuals: vec![residual(x[0] + x[1] - 3.0)],
            jacobian: Some(vec![vec![1.0, 1.0]]),
            inequalities: vec![InequalityState {
                value: x[0] - 1.0,
                gradient: vec![1.0, 0.0],
                multiplier: if is_active { 1.0 } else { 0.0 },
                active: is_active,
            }],
        })
    }
}

struct SquareRoot;

impl ClosureSystem for SquareRoot {
    fn evaluate(
        &mut self,
        x: &[f64],
        parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![residual(x[0] * x[0] - parameters[0])],
            jacobian: Some(vec![vec![2.0 * x[0]]]),
            inequalities: Vec::new(),
        })
    }
}

struct LinearParameter;

impl ClosureSystem for LinearParameter {
    fn evaluate(
        &mut self,
        x: &[f64],
        parameters: &[f64],
        _active: &[bool],
    ) -> Result<SystemEvaluation, String> {
        Ok(SystemEvaluation {
            residuals: vec![residual(x[0] - parameters[0])],
            jacobian: Some(vec![vec![1.0]]),
            inequalities: Vec::new(),
        })
    }
}

#[test]
fn newton_solves_a_nonlinear_square_system() {
    let declaration = declaration(2, 0, 2);
    let mut system = Nonlinear;
    let solved = solve(
        &declaration,
        &mut system,
        &[0.5, 0.8],
        &[],
        &SolverOptions::default(),
    )
    .expect("a closed nonlinear state");
    let expected = 0.5_f64.sqrt();
    assert!((solved.x[0] - expected).abs() < 1.0e-8);
    assert!((solved.x[1] - expected).abs() < 1.0e-8);
    assert_eq!(solved.certificate.diagnostics.dof, 0);
}

#[test]
fn a_finite_difference_jacobian_reaches_the_same_solution() {
    let declaration = declaration(1, 0, 1);
    let mut system = FiniteDifferenceRoot;
    let solved = solve(
        &declaration,
        &mut system,
        &[1.5],
        &[],
        &SolverOptions::default(),
    )
    .expect("a finite-difference solve");
    assert!((solved.x[0] - 2.0_f64.sqrt()).abs() < 1.0e-8);
}

#[test]
fn different_starts_reach_different_roots() {
    let declaration = declaration(1, 0, 1);
    let mut system = TwoRoots;
    let options = SolverOptions::default();
    let positive = solve(&declaration, &mut system, &[2.0], &[], &options).expect("positive root");
    let negative = solve(&declaration, &mut system, &[-2.0], &[], &options).expect("negative root");
    assert!((positive.x[0] - 1.0).abs() < 1.0e-8);
    assert!((negative.x[0] + 1.0).abs() < 1.0e-8);
    assert!(positive.x[0] > 0.0 && negative.x[0] < 0.0);
}

#[test]
fn an_iteration_limit_is_not_a_solution() {
    let declaration = declaration(1, 0, 1);
    let mut system = TwoRoots;
    let options = SolverOptions {
        max_iterations: 0,
        ..SolverOptions::default()
    };
    let failure = solve(&declaration, &mut system, &[2.0], &[], &options)
        .expect_err("a square root needs iterations");
    assert_eq!(failure.kind, SolveErrorKind::NotConverged);
    assert!(failure.refusal.is_none());
}

#[test]
fn the_active_set_activates_a_violated_bound_and_certifies() {
    let mut declaration = declaration(2, 0, 1);
    declaration.inequalities.push(Inequality {
        name: "x0 <= 1".to_string(),
        unit: "1".to_string(),
        scale: 1.0,
        kind: azoth_closure::InequalityKind::Bound,
    });
    let mut system = ActiveBound;
    let solved = solve(
        &declaration,
        &mut system,
        &[0.0, 0.0],
        &[],
        &SolverOptions::default(),
    )
    .expect("the violated bound becomes active");
    assert!((solved.x[0] - 1.0).abs() < 1.0e-9);
    assert!((solved.x[1] - 2.0).abs() < 1.0e-9);
    assert_eq!(solved.active, vec![true]);
    assert_eq!(solved.certificate.active_inequalities, vec![0]);
}

#[test]
fn continuation_reaches_a_target_along_two_step_sizes() {
    let declaration = declaration(1, 1, 1);
    let mut system = LinearParameter;
    let coarse = ContinuationOptions {
        step: 1.0,
        ..ContinuationOptions::default()
    };
    let fine = ContinuationOptions {
        step: 0.25,
        ..ContinuationOptions::default()
    };
    let coarse_states =
        continue_parameter(&declaration, &mut system, &[0.0], &[0.0], 0, 2.0, &coarse)
            .expect("coarse continuation");
    let fine_states = continue_parameter(&declaration, &mut system, &[0.0], &[0.0], 0, 2.0, &fine)
        .expect("fine continuation");
    assert_eq!(coarse_states.len(), 3);
    assert_eq!(fine_states.len(), 9);
    let coarse_last = &coarse_states[coarse_states.len() - 1];
    let fine_last = &fine_states[fine_states.len() - 1];
    assert!((coarse_last.x[0] - 2.0).abs() < 1.0e-10);
    assert!((fine_last.x[0] - 2.0).abs() < 1.0e-10);
}

#[test]
fn continuation_stops_at_a_fold_instead_of_crossing() {
    let declaration = declaration(1, 1, 1);
    let mut system = SquareRoot;
    let options = ContinuationOptions {
        solver: SolverOptions::default(),
        step: 0.25,
        max_steps: 100,
        fold_singular_value: 1.0e-4,
    };
    let failure = continue_parameter(&declaration, &mut system, &[1.0], &[1.0], 0, 0.0, &options)
        .expect_err("p = 0 is a fold");
    assert_eq!(failure.kind, ContinuationFailureKind::Fold);
    let last = failure.last.expect("the last state before the fold");
    assert!(last.parameters[0].abs() < 1.0e-12);
}

#[test]
fn sensitivity_matches_the_implicit_derivative() {
    let declaration = declaration(1, 1, 1);
    let mut system = SquareRoot;
    let solved = solve(
        &declaration,
        &mut system,
        &[1.5],
        &[1.0],
        &SolverOptions::default(),
    )
    .expect("the square-root state");
    let derivative = sensitivity(&declaration, &mut system, &solved).expect("a nonsingular state");
    assert_eq!(derivative.len(), 1);
    assert_eq!(derivative[0].len(), 1);
    assert!((derivative[0][0] - 0.5).abs() < 1.0e-7);
}
