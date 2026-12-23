//! The audit's own adversarial fixtures.
//!
//! Each fixture is a small synthetic calculation whose apparent closure is wrong in one
//! way. The audit must refuse it, and the refusal must carry the direction or combination
//! that exposes the error.

use azoth_closure::{
    AuditOptions, ClosureDeclaration, Domain, Equation, Evaluation, Inequality, InequalityKind,
    InequalityState, RefusalCode, Residual, Termination, Variable, certify,
};

fn variable(name: &str, scale: f64) -> Variable {
    Variable {
        name: name.to_string(),
        unit: "1".to_string(),
        scale,
        domain: None,
    }
}

fn equation(name: &str, scale: f64) -> Equation {
    Equation {
        name: name.to_string(),
        unit: "1".to_string(),
        scale,
    }
}

fn declaration(variables: usize, equations: usize) -> ClosureDeclaration {
    ClosureDeclaration {
        name: "fixture".to_string(),
        variables: (0..variables)
            .map(|index| variable(&format!("x{index}"), 1.0))
            .collect(),
        parameters: Vec::new(),
        equations: (0..equations)
            .map(|index| equation(&format!("F{index}"), 1.0))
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

fn evaluation(x: Vec<f64>, residuals: Vec<f64>, jacobian: Vec<Vec<f64>>) -> Evaluation {
    Evaluation {
        x,
        residuals: residuals.into_iter().map(residual).collect(),
        jacobian,
        inequalities: Vec::new(),
        termination: Termination::Converged,
        branch: None,
    }
}

fn options() -> AuditOptions {
    AuditOptions::default()
}

#[test]
fn a_closed_square_system_is_certified() {
    let declaration = declaration(2, 2);
    let evaluation = evaluation(
        vec![0.5, 0.5],
        vec![0.0, 0.0],
        vec![vec![1.0, 1.0], vec![1.0, -1.0]],
    );
    let certificate = certify(&declaration, &evaluation, &options()).expect("a closed state");
    assert_eq!(certificate.diagnostics.rank_equations, 2);
    assert_eq!(certificate.diagnostics.dof, 0);
    assert!(certificate.diagnostics.right_nullspace.is_empty());
    assert!(certificate.diagnostics.left_nullspace.is_empty());
    assert!(certificate.diagnostics.condition_number.is_some());
}

#[test]
fn one_equation_for_two_unknowns_is_underdetermined() {
    let declaration = declaration(2, 1);
    let evaluation = evaluation(vec![0.5, 0.5], vec![0.0], vec![vec![1.0, 1.0]]);
    let refusal = certify(&declaration, &evaluation, &options()).expect_err("one free direction");
    assert_eq!(refusal.code, RefusalCode::DegreeOfFreedomMismatch);
    let diagnostics = refusal.diagnostics.expect("rank diagnostics");
    assert_eq!(diagnostics.dof, 1);
    assert_eq!(diagnostics.right_nullspace.len(), 1);
    let direction = &diagnostics.right_nullspace[0];
    assert!((direction[0] + direction[1]).abs() < 1.0e-9);
}

#[test]
fn a_duplicate_equation_hides_a_missing_one() {
    // Two real equations for three unknowns, plus their sum as a third row.
    let declaration = declaration(3, 3);
    let evaluation = evaluation(
        vec![1.0, 1.0, 0.0],
        vec![0.0, 0.0, 0.0],
        vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![1.0, 1.0, 0.0],
        ],
    );
    let refusal =
        certify(&declaration, &evaluation, &options()).expect_err("the third variable is free");
    assert_eq!(refusal.code, RefusalCode::DegreeOfFreedomMismatch);
    let diagnostics = refusal.diagnostics.expect("rank diagnostics");
    assert_eq!(diagnostics.dof, 1);
    assert_eq!(diagnostics.rank_equations, 2);
    assert_eq!(diagnostics.left_nullspace.len(), 1);
    assert_eq!(diagnostics.right_nullspace.len(), 1);
}

#[test]
fn a_clamp_at_its_bound_supplies_no_equation() {
    // F1 = clamp(y, 0, 1) - 1 is zero at y = 1 but has zero derivative there. It looks
    // like a second equation and closes nothing.
    let declaration = declaration(2, 2);
    let evaluation = evaluation(
        vec![0.0, 1.0],
        vec![0.0, 0.0],
        vec![vec![1.0, 1.0], vec![0.0, 0.0]],
    );
    let refusal =
        certify(&declaration, &evaluation, &options()).expect_err("the clamp is not an equation");
    assert_eq!(refusal.code, RefusalCode::DegreeOfFreedomMismatch);
    assert_eq!(refusal.diagnostics.expect("rank diagnostics").dof, 1);
}

#[test]
fn a_residual_in_another_unit_is_refused_before_scaling() {
    let mut declaration = declaration(1, 1);
    declaration.variables[0].unit = "Pa".to_string();
    declaration.equations[0].unit = "Pa".to_string();
    let evaluation = Evaluation {
        x: vec![1.0e5],
        residuals: vec![Residual {
            value: 0.0,
            unit: "bar".to_string(),
        }],
        jacobian: vec![vec![1.0]],
        inequalities: Vec::new(),
        termination: Termination::Converged,
        branch: None,
    };
    let refusal = certify(&declaration, &evaluation, &options()).expect_err("bar is not Pa");
    assert_eq!(refusal.code, RefusalCode::UnitMismatch);
}

#[test]
fn a_plausible_non_zero_residual_is_refused() {
    let declaration = declaration(1, 1);
    let evaluation = evaluation(vec![1.0], vec![1.0e-6], vec![vec![1.0]]);
    let refusal =
        certify(&declaration, &evaluation, &options()).expect_err("residual above tolerance");
    assert_eq!(refusal.code, RefusalCode::ResidualTooLarge);
    let diagnostics = refusal.diagnostics.expect("residual diagnostics");
    assert_eq!(diagnostics.worst_equation.as_deref(), Some("F0"));
    assert!((diagnostics.scaled_residual_max - 1.0e-6).abs() < 1.0e-15);
}

#[test]
fn a_solver_at_its_iteration_limit_is_not_a_certificate() {
    let declaration = declaration(1, 1);
    let mut evaluation = evaluation(vec![1.0], vec![0.0], vec![vec![1.0]]);
    evaluation.termination = Termination::IterationLimit;
    let refusal = certify(&declaration, &evaluation, &options()).expect_err("not converged");
    assert_eq!(refusal.code, RefusalCode::NotConverged);
}

#[test]
fn a_value_outside_its_domain_is_refused() {
    let mut declaration = declaration(1, 1);
    declaration.variables[0].domain = Some(Domain {
        lower: Some(0.0),
        upper: Some(1.0),
    });
    let inside = evaluation(vec![1.0], vec![0.0], vec![vec![1.0]]);
    let certificate = certify(&declaration, &inside, &options()).expect("at the upper bound");
    assert_eq!(certificate.domain_margins, vec![Some(0.0)]);

    let outside = evaluation(vec![1.1], vec![0.0], vec![vec![1.0]]);
    let refusal = certify(&declaration, &outside, &options()).expect_err("above the upper bound");
    assert_eq!(refusal.code, RefusalCode::DomainViolation);
}

#[test]
fn a_declared_active_inequality_closes_a_direction() {
    let mut declaration = declaration(2, 1);
    declaration.inequalities.push(Inequality {
        name: "x0 <= 1".to_string(),
        unit: "1".to_string(),
        scale: 1.0,
        kind: InequalityKind::Bound,
    });
    let evaluation = Evaluation {
        x: vec![1.0, 1.0],
        residuals: vec![residual(0.0)],
        jacobian: vec![vec![1.0, 1.0]],
        inequalities: vec![InequalityState {
            value: 0.0,
            gradient: vec![1.0, 0.0],
            multiplier: 0.5,
            active: true,
        }],
        termination: Termination::Converged,
        branch: None,
    };
    let certificate =
        certify(&declaration, &evaluation, &options()).expect("the active bound closes it");
    assert_eq!(certificate.diagnostics.rank_equations, 1);
    assert_eq!(certificate.diagnostics.rank_active, 1);
    assert_eq!(certificate.diagnostics.dof, 0);
    assert_eq!(certificate.active_inequalities, vec![0]);
}

#[test]
fn a_bound_with_no_multiplier_is_not_an_active_constraint() {
    let mut declaration = declaration(2, 1);
    declaration.inequalities.push(Inequality {
        name: "x0 <= 1".to_string(),
        unit: "1".to_string(),
        scale: 1.0,
        kind: InequalityKind::Bound,
    });
    let evaluation = Evaluation {
        x: vec![1.0, 1.0],
        residuals: vec![residual(0.0)],
        jacobian: vec![vec![1.0, 1.0]],
        inequalities: vec![InequalityState {
            value: 0.0,
            gradient: vec![1.0, 0.0],
            multiplier: 0.0,
            active: true,
        }],
        termination: Termination::Converged,
        branch: None,
    };
    let refusal = certify(&declaration, &evaluation, &options())
        .expect_err("a zero multiplier is not strict complementarity");
    assert_eq!(refusal.code, RefusalCode::Complementarity);
}

#[test]
fn a_declared_redundant_equation_is_accepted_when_the_closure_holds() {
    let mut declaration = declaration(2, 3);
    declaration.declared_redundant = vec![2];
    let evaluation = evaluation(
        vec![1.0, 1.0],
        vec![0.0, 0.0, 0.0],
        vec![vec![1.0, 0.0], vec![0.0, 1.0], vec![1.0, 1.0]],
    );
    let certificate = certify(&declaration, &evaluation, &options()).expect("declared redundancy");
    assert_eq!(certificate.diagnostics.rank_equations, 2);
    assert_eq!(certificate.diagnostics.left_nullspace.len(), 1);
    assert_eq!(certificate.declared_redundant, vec![2]);
}

#[test]
fn a_stationary_point_violating_a_stability_inequality_is_refused() {
    let mut declaration = declaration(1, 1);
    declaration.inequalities.push(Inequality {
        name: "no trial phase lowers the objective".to_string(),
        unit: "1".to_string(),
        scale: 1.0,
        kind: InequalityKind::Stability,
    });
    let evaluation = Evaluation {
        x: vec![1.0],
        residuals: vec![residual(0.0)],
        jacobian: vec![vec![1.0]],
        inequalities: vec![InequalityState {
            value: 0.5,
            gradient: vec![0.0],
            multiplier: 0.0,
            active: false,
        }],
        termination: Termination::Converged,
        branch: None,
    };
    let refusal = certify(&declaration, &evaluation, &options())
        .expect_err("a violated stability inequality refuses the state");
    assert_eq!(refusal.code, RefusalCode::Complementarity);
}
