"""Solver, continuation and sensitivity fixtures for the closure contract."""

from __future__ import annotations

import math
from collections.abc import Sequence

import pytest

from azoth.closure import (
    ClosureDeclaration,
    ContinuationFailure,
    ContinuationFailureKind,
    ContinuationOptions,
    Equation,
    Inequality,
    InequalityKind,
    InequalityState,
    Parameter,
    Residual,
    SolveError,
    SolveErrorKind,
    SolverOptions,
    SystemEvaluation,
    Variable,
    continue_parameter,
    sensitivity,
    solve,
)


def _variable(name: str) -> Variable:
    return Variable(name=name, unit="1", scale=1.0)


def _declaration(variables: int, parameters: int, equations: int) -> ClosureDeclaration:
    return ClosureDeclaration(
        name="solver-fixture",
        variables=tuple(_variable(f"x{index}") for index in range(variables)),
        equations=tuple(
            Equation(name=f"F{index}", unit="1", scale=1.0) for index in range(equations)
        ),
        parameters=tuple(
            Parameter(name=f"p{index}", unit="1", scale=1.0) for index in range(parameters)
        ),
    )


def _residual(value: float) -> Residual:
    return Residual(value=value, unit="1")


class Nonlinear:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(
                _residual(x[0] * x[0] + x[1] * x[1] - 1.0),
                _residual(x[0] - x[1]),
            ),
            jacobian=((2.0 * x[0], 2.0 * x[1]), (1.0, -1.0)),
        )


class TwoRoots:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(_residual(x[0] * x[0] - 1.0),),
            jacobian=((2.0 * x[0],),),
        )


class FiniteDifferenceRoot:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(_residual(x[0] * x[0] - 2.0),),
            jacobian=None,
        )


class ActiveBound:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        is_active = active[0]
        return SystemEvaluation(
            residuals=(_residual(x[0] + x[1] - 3.0),),
            jacobian=((1.0, 1.0),),
            inequalities=(
                InequalityState(
                    value=x[0] - 1.0,
                    gradient=(1.0, 0.0),
                    multiplier=1.0 if is_active else 0.0,
                    active=is_active,
                ),
            ),
        )


class SquareRoot:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(_residual(x[0] * x[0] - parameters[0]),),
            jacobian=((2.0 * x[0],),),
        )


class LinearParameter:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(_residual(x[0] - parameters[0]),),
            jacobian=((1.0,),),
        )


def test_newton_solves_a_nonlinear_square_system() -> None:
    solved = solve(_declaration(2, 0, 2), Nonlinear(), (0.5, 0.8), (), SolverOptions())
    expected = math.sqrt(0.5)
    assert abs(solved.x[0] - expected) < 1.0e-8
    assert abs(solved.x[1] - expected) < 1.0e-8
    assert solved.certificate.diagnostics.dof == 0


def test_a_finite_difference_jacobian_reaches_the_same_solution() -> None:
    solved = solve(_declaration(1, 0, 1), FiniteDifferenceRoot(), (1.5,), (), SolverOptions())
    assert abs(solved.x[0] - math.sqrt(2.0)) < 1.0e-8


def test_different_starts_reach_different_roots() -> None:
    options = SolverOptions()
    positive = solve(_declaration(1, 0, 1), TwoRoots(), (2.0,), (), options)
    negative = solve(_declaration(1, 0, 1), TwoRoots(), (-2.0,), (), options)
    assert abs(positive.x[0] - 1.0) < 1.0e-8
    assert abs(negative.x[0] + 1.0) < 1.0e-8


def test_an_iteration_limit_is_not_a_solution() -> None:
    options = SolverOptions(max_iterations=0)
    with pytest.raises(SolveError) as caught:
        solve(_declaration(1, 0, 1), TwoRoots(), (2.0,), (), options)
    assert caught.value.kind is SolveErrorKind.NOT_CONVERGED
    assert caught.value.refusal is None


def test_the_active_set_activates_a_violated_bound_and_certifies() -> None:
    declaration = ClosureDeclaration(
        name="solver-fixture",
        variables=(_variable("x0"), _variable("x1")),
        equations=(Equation(name="F0", unit="1", scale=1.0),),
        inequalities=(Inequality(name="x0 <= 1", unit="1", scale=1.0, kind=InequalityKind.BOUND),),
    )
    solved = solve(declaration, ActiveBound(), (0.0, 0.0), (), SolverOptions())
    assert abs(solved.x[0] - 1.0) < 1.0e-9
    assert abs(solved.x[1] - 2.0) < 1.0e-9
    assert solved.active == (True,)
    assert solved.certificate.active_inequalities == (0,)


def test_continuation_reaches_a_target_along_two_step_sizes() -> None:
    declaration = _declaration(1, 1, 1)
    coarse = ContinuationOptions(step=1.0)
    fine = ContinuationOptions(step=0.25)
    coarse_states = continue_parameter(
        declaration, LinearParameter(), (0.0,), (0.0,), 0, 2.0, coarse
    )
    fine_states = continue_parameter(declaration, LinearParameter(), (0.0,), (0.0,), 0, 2.0, fine)
    assert len(coarse_states) == 3
    assert len(fine_states) == 9
    assert abs(coarse_states[-1].x[0] - 2.0) < 1.0e-10
    assert abs(fine_states[-1].x[0] - 2.0) < 1.0e-10


def test_continuation_stops_at_a_fold_instead_of_crossing() -> None:
    options = ContinuationOptions(step=0.25, fold_singular_value=1.0e-4)
    with pytest.raises(ContinuationFailure) as caught:
        continue_parameter(_declaration(1, 1, 1), SquareRoot(), (1.0,), (1.0,), 0, 0.0, options)
    failure = caught.value
    assert failure.kind is ContinuationFailureKind.FOLD
    assert failure.last is not None
    assert abs(failure.last.parameters[0]) < 1.0e-12


def test_sensitivity_matches_the_implicit_derivative() -> None:
    declaration = _declaration(1, 1, 1)
    system = SquareRoot()
    solved = solve(declaration, system, (1.5,), (1.0,), SolverOptions())
    derivative = sensitivity(declaration, system, solved)
    assert len(derivative) == 1
    assert len(derivative[0]) == 1
    assert abs(derivative[0][0] - 0.5) < 1.0e-7
