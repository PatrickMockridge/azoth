"""The Python mirror of the closure audit, on the same adversarial fixtures as Rust."""

from __future__ import annotations

import pytest

from azoth.closure import (
    AuditOptions,
    ClosureDeclaration,
    ClosureRefusal,
    Domain,
    Equation,
    Evaluation,
    Inequality,
    InequalityKind,
    InequalityState,
    RefusalCode,
    Residual,
    Termination,
    Variable,
    certify,
)


def _variable(name: str, scale: float = 1.0) -> Variable:
    return Variable(name=name, unit="1", scale=scale)


def _equation(name: str, scale: float = 1.0) -> Equation:
    return Equation(name=name, unit="1", scale=scale)


def _declaration(variables: int, equations: int) -> ClosureDeclaration:
    return ClosureDeclaration(
        name="fixture",
        variables=tuple(_variable(f"x{index}") for index in range(variables)),
        equations=tuple(_equation(f"F{index}") for index in range(equations)),
    )


def _evaluation(
    x: tuple[float, ...],
    residuals: tuple[float, ...],
    jacobian: tuple[tuple[float, ...], ...],
) -> Evaluation:
    return Evaluation(
        x=x,
        residuals=tuple(Residual(value=value, unit="1") for value in residuals),
        jacobian=jacobian,
    )


def _refused(declaration: ClosureDeclaration, evaluation: Evaluation) -> ClosureRefusal:
    with pytest.raises(ClosureRefusal) as caught:
        certify(declaration, evaluation, AuditOptions())
    return caught.value


def test_a_closed_square_system_is_certified() -> None:
    certificate = certify(
        _declaration(2, 2),
        _evaluation((0.5, 0.5), (0.0, 0.0), ((1.0, 1.0), (1.0, -1.0))),
        AuditOptions(),
    )
    assert certificate.diagnostics.rank_equations == 2
    assert certificate.diagnostics.dof == 0
    assert certificate.diagnostics.right_nullspace == ()
    assert certificate.diagnostics.left_nullspace == ()
    assert certificate.diagnostics.condition_number is not None


def test_one_equation_for_two_unknowns_is_underdetermined() -> None:
    refusal = _refused(_declaration(2, 1), _evaluation((0.5, 0.5), (0.0,), ((1.0, 1.0),)))
    assert refusal.code is RefusalCode.DEGREE_OF_FREEDOM_MISMATCH
    assert refusal.diagnostics is not None
    diagnostics = refusal.diagnostics
    assert diagnostics.dof == 1
    assert len(diagnostics.right_nullspace) == 1
    direction = diagnostics.right_nullspace[0]
    assert abs(direction[0] + direction[1]) < 1.0e-9


def test_a_duplicate_equation_hides_a_missing_one() -> None:
    refusal = _refused(
        _declaration(3, 3),
        _evaluation(
            (1.0, 1.0, 0.0),
            (0.0, 0.0, 0.0),
            ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (1.0, 1.0, 0.0)),
        ),
    )
    assert refusal.code is RefusalCode.DEGREE_OF_FREEDOM_MISMATCH
    assert refusal.diagnostics is not None
    diagnostics = refusal.diagnostics
    assert diagnostics.dof == 1
    assert diagnostics.rank_equations == 2
    assert len(diagnostics.left_nullspace) == 1
    assert len(diagnostics.right_nullspace) == 1


def test_a_clamp_at_its_bound_supplies_no_equation() -> None:
    refusal = _refused(
        _declaration(2, 2),
        _evaluation((0.0, 1.0), (0.0, 0.0), ((1.0, 1.0), (0.0, 0.0))),
    )
    assert refusal.code is RefusalCode.DEGREE_OF_FREEDOM_MISMATCH
    assert refusal.diagnostics is not None
    assert refusal.diagnostics.dof == 1


def test_a_residual_in_another_unit_is_refused_before_scaling() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(Variable(name="P", unit="Pa", scale=1.0e5),),
        equations=(Equation(name="F", unit="Pa", scale=1.0e5),),
    )
    evaluation = Evaluation(
        x=(1.0e5,),
        residuals=(Residual(value=0.0, unit="bar"),),
        jacobian=((1.0,),),
    )
    refusal = _refused(declaration, evaluation)
    assert refusal.code is RefusalCode.UNIT_MISMATCH


def test_a_plausible_non_zero_residual_is_refused() -> None:
    refusal = _refused(_declaration(1, 1), _evaluation((1.0,), (1.0e-6,), ((1.0,),)))
    assert refusal.code is RefusalCode.RESIDUAL_TOO_LARGE
    assert refusal.diagnostics is not None
    assert refusal.diagnostics.worst_equation == "F0"
    assert abs(refusal.diagnostics.scaled_residual_max - 1.0e-6) < 1.0e-15


def test_a_solver_at_its_iteration_limit_is_not_a_certificate() -> None:
    evaluation = Evaluation(
        x=(1.0,),
        residuals=(Residual(value=0.0, unit="1"),),
        jacobian=((1.0,),),
        termination=Termination.ITERATION_LIMIT,
    )
    refusal = _refused(_declaration(1, 1), evaluation)
    assert refusal.code is RefusalCode.NOT_CONVERGED


def test_a_value_outside_its_domain_is_refused() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(
            Variable(
                name="x0",
                unit="1",
                scale=1.0,
                domain=Domain(lower=0.0, upper=1.0),
            ),
        ),
        equations=(_equation("F0"),),
    )
    certificate = certify(declaration, _evaluation((1.0,), (0.0,), ((1.0,),)), AuditOptions())
    assert certificate.domain_margins == (0.0,)
    refusal = _refused(declaration, _evaluation((1.1,), (0.0,), ((1.0,),)))
    assert refusal.code is RefusalCode.DOMAIN_VIOLATION


def test_a_declared_active_inequality_closes_a_direction() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(_variable("x0"), _variable("x1")),
        equations=(_equation("F0"),),
        inequalities=(
            Inequality(
                name="x0 <= 1",
                unit="1",
                scale=1.0,
                kind=InequalityKind.BOUND,
            ),
        ),
    )
    evaluation = Evaluation(
        x=(1.0, 1.0),
        residuals=(Residual(value=0.0, unit="1"),),
        jacobian=((1.0, 1.0),),
        inequalities=(
            InequalityState(
                value=0.0,
                gradient=(1.0, 0.0),
                multiplier=0.5,
                active=True,
            ),
        ),
    )
    certificate = certify(declaration, evaluation, AuditOptions())
    assert certificate.diagnostics.rank_equations == 1
    assert certificate.diagnostics.rank_active == 1
    assert certificate.diagnostics.dof == 0
    assert certificate.active_inequalities == (0,)


def test_an_active_bound_with_zero_multiplier_is_refused() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(_variable("x0"), _variable("x1")),
        equations=(_equation("F0"),),
        inequalities=(Inequality(name="x0 <= 1", unit="1", scale=1.0),),
    )
    evaluation = Evaluation(
        x=(1.0, 1.0),
        residuals=(Residual(value=0.0, unit="1"),),
        jacobian=((1.0, 1.0),),
        inequalities=(
            InequalityState(
                value=0.0,
                gradient=(1.0, 0.0),
                multiplier=0.0,
                active=True,
            ),
        ),
    )
    refusal = _refused(declaration, evaluation)
    assert refusal.code is RefusalCode.COMPLEMENTARITY


def test_a_declared_redundant_equation_is_accepted_when_the_closure_holds() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(_variable("x0"), _variable("x1")),
        equations=(_equation("F0"), _equation("F1"), _equation("F2")),
        declared_redundant=(2,),
    )
    certificate = certify(
        declaration,
        _evaluation(
            (1.0, 1.0),
            (0.0, 0.0, 0.0),
            ((1.0, 0.0), (0.0, 1.0), (1.0, 1.0)),
        ),
        AuditOptions(),
    )
    assert certificate.diagnostics.rank_equations == 2
    assert len(certificate.diagnostics.left_nullspace) == 1
    assert certificate.declared_redundant == (2,)


def test_a_stationary_point_violating_a_stability_inequality_is_refused() -> None:
    declaration = ClosureDeclaration(
        name="fixture",
        variables=(_variable("x0"),),
        equations=(_equation("F0"),),
        inequalities=(
            Inequality(
                name="no trial phase lowers the objective",
                unit="1",
                scale=1.0,
                kind=InequalityKind.STABILITY,
            ),
        ),
    )
    evaluation = Evaluation(
        x=(1.0,),
        residuals=(Residual(value=0.0, unit="1"),),
        jacobian=((1.0,),),
        inequalities=(
            InequalityState(
                value=0.5,
                gradient=(0.0,),
                multiplier=0.0,
                active=False,
            ),
        ),
    )
    refusal = _refused(declaration, evaluation)
    assert refusal.code is RefusalCode.COMPLEMENTARITY
