"""Closure declarations, degree-of-freedom audit and certificates.

This is the Python mirror of ``azoth-closure``. It is an explicit azoth extension, not a
NeqSim port. The normative statement is ``docs/src/calculus/closure.md``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass, field
from enum import Enum
from typing import Any, Protocol

from azoth.closure.provenance import closure_provenance

_MAX_SWEEPS = 60
_JACOBI_TOLERANCE = 1.0e-15


class InequalityKind(Enum):
    """What a declared inequality represents."""

    BOUND = "bound"
    STABILITY = "stability"


class Termination(Enum):
    """How a solver says it stopped."""

    CONVERGED = "converged"
    ITERATION_LIMIT = "iteration_limit"
    LINE_SEARCH_FAILED = "line_search_failed"
    BOUND_ACTIVE = "bound_active"
    OTHER = "other"


class RefusalCode(Enum):
    """Why the audit refused a declaration or evaluation."""

    INVALID_DECLARATION = "invalid_declaration"
    SHAPE_MISMATCH = "shape_mismatch"
    NON_FINITE = "non_finite"
    UNIT_MISMATCH = "unit_mismatch"
    NOT_CONVERGED = "not_converged"
    RESIDUAL_TOO_LARGE = "residual_too_large"
    DEGREE_OF_FREEDOM_MISMATCH = "degree_of_freedom_mismatch"
    REDUNDANT_EQUATIONS = "redundant_equations"
    INEQUALITY = "inequality"
    COMPLEMENTARITY = "complementarity"
    DOMAIN_VIOLATION = "domain_violation"


@dataclass(frozen=True)
class Domain:
    """A declared bound on a variable, in the variable's unit."""

    lower: float | None = None
    upper: float | None = None


@dataclass(frozen=True)
class Variable:
    """One free unknown of the calculation."""

    name: str
    unit: str
    scale: float
    domain: Domain | None = None


@dataclass(frozen=True)
class Parameter:
    """One parameter held fixed for a direction."""

    name: str
    unit: str
    scale: float


@dataclass(frozen=True)
class Equation:
    """One equality residual ``F_i(x; p) = 0``."""

    name: str
    unit: str
    scale: float


@dataclass(frozen=True)
class Inequality:
    """One declared inequality ``g(x; p) <= 0``."""

    name: str
    unit: str
    scale: float
    kind: InequalityKind = InequalityKind.BOUND


@dataclass(frozen=True)
class ClosureDeclaration:
    """The complete declaration of a closure-critical calculation."""

    name: str
    variables: tuple[Variable, ...]
    equations: tuple[Equation, ...]
    parameters: tuple[Parameter, ...] = ()
    inequalities: tuple[Inequality, ...] = ()
    declared_dof: int = 0
    declared_redundant: tuple[int, ...] = ()
    branch: str | None = None


@dataclass(frozen=True)
class Residual:
    """A residual in the unit it was actually produced in."""

    value: float
    unit: str


@dataclass(frozen=True)
class InequalityState:
    """The evaluated state of one declared inequality, with ``g(x) <= 0``."""

    value: float
    gradient: tuple[float, ...]
    multiplier: float
    active: bool


@dataclass(frozen=True)
class Evaluation:
    """One evaluated state of the declared calculation."""

    x: tuple[float, ...]
    residuals: tuple[Residual, ...]
    jacobian: tuple[tuple[float, ...], ...]
    inequalities: tuple[InequalityState, ...] = ()
    termination: Termination = Termination.CONVERGED
    branch: str | None = None


@dataclass(frozen=True)
class AuditOptions:
    """The tolerances the audit applies after scaling."""

    residual_tolerance: float = 1.0e-9
    rank_relative_tolerance: float = 1.0e-10


@dataclass(frozen=True)
class ClosureDiagnostics:
    """The numerical record every audit produces."""

    rank_equations: int
    rank_active: int
    dof: int
    singular_values: tuple[float, ...]
    condition_number: float | None
    right_nullspace: tuple[tuple[float, ...], ...]
    left_nullspace: tuple[tuple[float, ...], ...]
    scaled_residuals: tuple[float, ...]
    scaled_residual_max: float
    worst_equation: str | None


@dataclass(frozen=True)
class ClosureCertificate:
    """A certified evaluation."""

    name: str
    branch: str | None
    termination: Termination
    declared_dof: int
    active_inequalities: tuple[int, ...]
    declared_redundant: tuple[int, ...]
    domain_margins: tuple[float | None, ...]
    diagnostics: ClosureDiagnostics
    provenance: dict[str, Any]


class ClosureRefusal(Exception):
    """Why the audit did not issue a certificate."""

    def __init__(
        self,
        code: RefusalCode,
        message: str,
        diagnostics: ClosureDiagnostics | None = None,
    ) -> None:
        super().__init__(message)
        self.code: RefusalCode = code
        self.message: str = message
        self.diagnostics: ClosureDiagnostics | None = diagnostics


def _svd_right(matrix: list[list[float]]) -> tuple[list[float], list[list[float]]]:
    rows = len(matrix)
    cols = len(matrix[0])
    work = [row[:] for row in matrix]
    right = [[0.0] * cols for _ in range(cols)]
    for index in range(cols):
        right[index][index] = 1.0

    for _ in range(_MAX_SWEEPS):
        rotated = False
        for p in range(cols):
            for q in range(p + 1, cols):
                alpha = sum(row[p] * row[p] for row in work)
                beta = sum(row[q] * row[q] for row in work)
                gamma = sum(row[p] * row[q] for row in work)
                scale = math.sqrt(alpha * beta)
                if scale == 0.0 or abs(gamma) <= _JACOBI_TOLERANCE * scale:
                    continue
                tau = (beta - alpha) / (2.0 * gamma)
                root = math.sqrt(1.0 + tau * tau)
                t_value = 1.0 / (tau + root) if tau >= 0.0 else -1.0 / (-tau + root)
                cosine = 1.0 / math.sqrt(1.0 + t_value * t_value)
                sine = cosine * t_value
                for row in work:
                    held = row[p]
                    turned = row[q]
                    row[p] = cosine * held - sine * turned
                    row[q] = sine * held + cosine * turned
                for row in right:
                    held = row[p]
                    turned = row[q]
                    row[p] = cosine * held - sine * turned
                    row[q] = sine * held + cosine * turned
                rotated = True
        if not rotated:
            break

    pairs = [
        (
            math.sqrt(sum(work[row][column] ** 2 for row in range(rows))),
            [right[row][column] for row in range(cols)],
        )
        for column in range(cols)
    ]
    pairs.sort(key=lambda pair: pair[0], reverse=True)
    return [pair[0] for pair in pairs], [pair[1] for pair in pairs]


def _rank_from(singular_values: list[float], relative_tolerance: float) -> int:
    largest = singular_values[0] if singular_values else 0.0
    threshold = largest * relative_tolerance
    return sum(1 for sigma in singular_values if sigma > threshold)


def _nullspace(
    singular_values: list[float],
    right_vectors: list[list[float]],
    relative_tolerance: float,
) -> list[list[float]]:
    largest = singular_values[0] if singular_values else 0.0
    threshold = largest * relative_tolerance
    return [
        vector
        for sigma, vector in zip(singular_values, right_vectors, strict=True)
        if sigma <= threshold
    ]


def _left_nullspace(matrix: list[list[float]], relative_tolerance: float) -> list[list[float]]:
    rows = len(matrix)
    cols = len(matrix[0]) if matrix else 0
    if rows == 0 or cols == 0:
        return []
    transpose = [[matrix[row][column] for row in range(rows)] for column in range(cols)]
    singular, vectors = _svd_right(transpose)
    return _nullspace(singular, vectors, relative_tolerance)


def _refuse(code: RefusalCode, message: str) -> ClosureRefusal:
    return ClosureRefusal(code, message)


def _validate_declaration(declaration: ClosureDeclaration) -> None:
    if not declaration.variables:
        raise _refuse(
            RefusalCode.INVALID_DECLARATION,
            "a closure-critical calculation declares no variables",
        )
    if not declaration.equations:
        raise _refuse(
            RefusalCode.INVALID_DECLARATION,
            "a closure-critical calculation declares no equations",
        )
    for variable in declaration.variables:
        if not variable.name or not variable.unit:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                "every variable needs a name and a unit",
            )
        if not math.isfinite(variable.scale) or variable.scale <= 0.0:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"variable `{variable.name}` has scale {variable.scale}, which is not a "
                "positive finite number",
            )
        if variable.domain is not None:
            _validate_domain(variable)
    for parameter in declaration.parameters:
        if not parameter.name or not parameter.unit:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                "every parameter needs a name and a unit",
            )
        if not math.isfinite(parameter.scale) or parameter.scale <= 0.0:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"parameter `{parameter.name}` has scale {parameter.scale}, which is not a "
                "positive finite number",
            )
    for equation in declaration.equations:
        if not equation.name or not equation.unit:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                "every equation needs a name and a unit",
            )
        if not math.isfinite(equation.scale) or equation.scale <= 0.0:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"equation `{equation.name}` has scale {equation.scale}, which is not a "
                "positive finite number",
            )
    for inequality in declaration.inequalities:
        if not inequality.name or not inequality.unit:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                "every inequality needs a name and a unit",
            )
        if not math.isfinite(inequality.scale) or inequality.scale <= 0.0:
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"inequality `{inequality.name}` has scale {inequality.scale}, which is not "
                "a positive finite number",
            )
    for index in declaration.declared_redundant:
        if index < 0 or index >= len(declaration.equations):
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"declared redundant equation index {index} is outside "
                f"{len(declaration.equations)} equations",
            )
    if len(set(declaration.declared_redundant)) != len(declaration.declared_redundant):
        raise _refuse(
            RefusalCode.INVALID_DECLARATION,
            "a redundant equation index is declared twice",
        )


def _validate_domain(variable: Variable) -> None:
    domain = variable.domain
    # claim-ok: test_a_value_outside_its_domain_is_refused
    assert domain is not None
    for bound in (domain.lower, domain.upper):
        if bound is not None and not math.isfinite(bound):
            raise _refuse(
                RefusalCode.INVALID_DECLARATION,
                f"variable `{variable.name}` has a non-finite domain bound",
            )
    if domain.lower is not None and domain.upper is not None and domain.lower > domain.upper:
        raise _refuse(
            RefusalCode.INVALID_DECLARATION,
            f"variable `{variable.name}` has a lower bound {domain.lower} above its upper "
            f"bound {domain.upper}",
        )
    if domain.lower is None and domain.upper is None:
        raise _refuse(
            RefusalCode.INVALID_DECLARATION,
            f"variable `{variable.name}` has an empty domain",
        )


def _validate_shape(declaration: ClosureDeclaration, evaluation: Evaluation) -> None:
    variables = len(declaration.variables)
    equations = len(declaration.equations)
    if len(evaluation.x) != variables:
        raise _refuse(
            RefusalCode.SHAPE_MISMATCH,
            f"evaluation has {len(evaluation.x)} state values for {variables} variables",
        )
    if len(evaluation.residuals) != equations:
        raise _refuse(
            RefusalCode.SHAPE_MISMATCH,
            f"evaluation has {len(evaluation.residuals)} residuals for {equations} equations",
        )
    if len(evaluation.jacobian) != equations:
        raise _refuse(
            RefusalCode.SHAPE_MISMATCH,
            f"evaluation has {len(evaluation.jacobian)} Jacobian rows for {equations} equations",
        )
    for row, values in enumerate(evaluation.jacobian):
        if len(values) != variables:
            raise _refuse(
                RefusalCode.SHAPE_MISMATCH,
                f"Jacobian row {row} has {len(values)} entries for {variables} variables",
            )
    if len(evaluation.inequalities) != len(declaration.inequalities):
        raise _refuse(
            RefusalCode.SHAPE_MISMATCH,
            f"evaluation has {len(evaluation.inequalities)} inequality states for "
            f"{len(declaration.inequalities)} declared inequalities",
        )
    for index, state in enumerate(evaluation.inequalities):
        if len(state.gradient) != variables:
            raise _refuse(
                RefusalCode.SHAPE_MISMATCH,
                f"inequality {index} has {len(state.gradient)} gradient entries for "
                f"{variables} variables",
            )


def _validate_finite(declaration: ClosureDeclaration, evaluation: Evaluation) -> None:
    for index, value in enumerate(evaluation.x):
        if not math.isfinite(value):
            raise _refuse(
                RefusalCode.NON_FINITE,
                f"state value {value} for `{declaration.variables[index].name}` is not finite",
            )
    for index, residual in enumerate(evaluation.residuals):
        if not math.isfinite(residual.value):
            raise _refuse(
                RefusalCode.NON_FINITE,
                f"residual {residual.value} for `{declaration.equations[index].name}` is not "
                "finite",
            )
    for row, values in enumerate(evaluation.jacobian):
        for column, value in enumerate(values):
            if not math.isfinite(value):
                raise _refuse(
                    RefusalCode.NON_FINITE,
                    f"Jacobian entry [{row}][{column}] for "
                    f"`{declaration.equations[row].name}` is not finite",
                )
    for index, state in enumerate(evaluation.inequalities):
        if not math.isfinite(state.value) or not math.isfinite(state.multiplier):
            raise _refuse(
                RefusalCode.NON_FINITE,
                f"inequality `{declaration.inequalities[index].name}` has a non-finite value "
                "or multiplier",
            )
        for column, value in enumerate(state.gradient):
            if not math.isfinite(value):
                raise _refuse(
                    RefusalCode.NON_FINITE,
                    f"inequality `{declaration.inequalities[index].name}` gradient entry "
                    f"{column} is not finite",
                )


def _validate_units(declaration: ClosureDeclaration, evaluation: Evaluation) -> None:
    for equation, residual in zip(declaration.equations, evaluation.residuals, strict=True):
        if residual.unit != equation.unit:
            raise _refuse(
                RefusalCode.UNIT_MISMATCH,
                f"equation `{equation.name}` declares unit `{equation.unit}` but its residual "
                f"was produced in `{residual.unit}`",
            )


def _validate_state(
    declaration: ClosureDeclaration,
    evaluation: Evaluation,
    options: AuditOptions,
) -> None:
    if evaluation.termination is not Termination.CONVERGED:
        raise _refuse(
            RefusalCode.NOT_CONVERGED,
            f"the solver stopped with `{evaluation.termination.value}`, which is not a "
            "solution certificate",
        )
    for variable, value in zip(declaration.variables, evaluation.x, strict=True):
        if variable.domain is not None:
            lower = variable.domain.lower
            upper = variable.domain.upper
            if lower is not None and value < lower:
                raise _refuse(
                    RefusalCode.DOMAIN_VIOLATION,
                    f"variable `{variable.name}` value {value} is below its declared lower "
                    f"bound {lower}",
                )
            if upper is not None and value > upper:
                raise _refuse(
                    RefusalCode.DOMAIN_VIOLATION,
                    f"variable `{variable.name}` value {value} is above its declared upper "
                    f"bound {upper}",
                )
    for inequality, state in zip(declaration.inequalities, evaluation.inequalities, strict=True):
        scaled = state.value / inequality.scale
        if state.active:
            if abs(scaled) > options.residual_tolerance:
                raise _refuse(
                    RefusalCode.COMPLEMENTARITY,
                    f"active inequality `{inequality.name}` has scaled value {scaled}, not zero",
                )
            if state.multiplier <= 0.0:
                raise _refuse(
                    RefusalCode.COMPLEMENTARITY,
                    f"active inequality `{inequality.name}` has multiplier "
                    f"{state.multiplier}; strict complementarity needs a positive one",
                )
        else:
            if scaled > options.residual_tolerance:
                raise _refuse(
                    RefusalCode.COMPLEMENTARITY,
                    f"inactive inequality `{inequality.name}` is violated with scaled value "
                    f"{scaled}",
                )
            if abs(state.multiplier) > options.residual_tolerance:
                raise _refuse(
                    RefusalCode.COMPLEMENTARITY,
                    f"inactive inequality `{inequality.name}` carries multiplier "
                    f"{state.multiplier}",
                )


def _diagnostics(
    declaration: ClosureDeclaration, evaluation: Evaluation, options: AuditOptions
) -> ClosureDiagnostics:
    variables = declaration.variables
    equations = declaration.equations
    scaled_jacobian = [
        [
            evaluation.jacobian[row][column] * variable.scale / equation.scale
            for column, variable in enumerate(variables)
        ]
        for row, equation in enumerate(equations)
    ]
    equation_singular, _ = _svd_right(scaled_jacobian)
    rank_equations = _rank_from(equation_singular, options.rank_relative_tolerance)
    left = _left_nullspace(scaled_jacobian, options.rank_relative_tolerance)

    combined = [row[:] for row in scaled_jacobian]
    for index, inequality in enumerate(declaration.inequalities):
        state = evaluation.inequalities[index]
        if state.active:
            combined.append(
                [
                    state.gradient[column] * variable.scale / inequality.scale
                    for column, variable in enumerate(variables)
                ]
            )
    combined_singular, combined_vectors = _svd_right(combined)
    rank_combined = _rank_from(combined_singular, options.rank_relative_tolerance)
    rank_active = max(0, rank_combined - rank_equations)
    dof = max(0, len(variables) - rank_combined)
    right = _nullspace(combined_singular, combined_vectors, options.rank_relative_tolerance)
    if rank_combined == len(variables) and variables:
        last = combined_singular[len(variables) - 1]
        condition = combined_singular[0] / last if last > 0.0 else None
    else:
        condition = None

    scaled_residuals = tuple(
        evaluation.residuals[index].value / equation.scale
        for index, equation in enumerate(equations)
    )
    worst_index = max(
        range(len(equations)),
        key=lambda index: abs(scaled_residuals[index]),
    )
    return ClosureDiagnostics(
        rank_equations=rank_equations,
        rank_active=rank_active,
        dof=dof,
        singular_values=tuple(combined_singular),
        condition_number=condition,
        right_nullspace=tuple(tuple(vector) for vector in right),
        left_nullspace=tuple(tuple(vector) for vector in left),
        scaled_residuals=scaled_residuals,
        scaled_residual_max=abs(scaled_residuals[worst_index]),
        worst_equation=equations[worst_index].name,
    )


def _domain_margins(
    declaration: ClosureDeclaration, evaluation: Evaluation
) -> tuple[float | None, ...]:
    margins: list[float | None] = []
    for variable, value in zip(declaration.variables, evaluation.x, strict=True):
        domain = variable.domain
        if domain is None:
            margins.append(None)
            continue
        lower = math.inf if domain.lower is None else value - domain.lower
        upper = math.inf if domain.upper is None else domain.upper - value
        margins.append(min(lower, upper))
    return tuple(margins)


def certify(
    declaration: ClosureDeclaration,
    evaluation: Evaluation,
    options: AuditOptions | None = None,
) -> ClosureCertificate:
    """Audit an evaluation and return its certificate.

    Raises ``ClosureRefusal`` if the declaration is malformed, the evaluation is not a
    converged and correctly shaped state, a residual is in another unit, the residual,
    complementarity or domain condition fails, the free dimension differs from the
    declaration, or a left null space is not covered by a declared redundant equation.
    """
    tolerances = options if options is not None else AuditOptions()
    _validate_declaration(declaration)
    _validate_shape(declaration, evaluation)
    _validate_finite(declaration, evaluation)
    _validate_units(declaration, evaluation)
    _validate_state(declaration, evaluation, tolerances)

    record = _diagnostics(declaration, evaluation, tolerances)
    if record.scaled_residual_max > tolerances.residual_tolerance:
        raise ClosureRefusal(
            RefusalCode.RESIDUAL_TOO_LARGE,
            f"largest scaled residual is {record.scaled_residual_max} at "
            f"`{record.worst_equation}`, above {tolerances.residual_tolerance}",
            record,
        )
    if record.dof != declaration.declared_dof:
        raise ClosureRefusal(
            RefusalCode.DEGREE_OF_FREEDOM_MISMATCH,
            f"the evaluation has {record.dof} free direction(s) against a declared "
            f"{declaration.declared_dof}. Right null space: {record.right_nullspace}",
            record,
        )
    if len(record.left_nullspace) > len(declaration.declared_redundant):
        raise ClosureRefusal(
            RefusalCode.REDUNDANT_EQUATIONS,
            f"the equality Jacobian has {len(record.left_nullspace)} cancelling combination(s) "
            "not covered by the declared redundant equations: "
            f"{record.left_nullspace}",
            record,
        )

    active = tuple(index for index, state in enumerate(evaluation.inequalities) if state.active)
    return ClosureCertificate(
        name=declaration.name,
        branch=evaluation.branch if evaluation.branch is not None else declaration.branch,
        termination=evaluation.termination,
        declared_dof=declaration.declared_dof,
        active_inequalities=active,
        declared_redundant=declaration.declared_redundant,
        domain_margins=_domain_margins(declaration, evaluation),
        diagnostics=record,
        provenance=closure_provenance(),
    )


@dataclass(frozen=True)
class SystemEvaluation:
    """One evaluation of a closure system."""

    residuals: tuple[Residual, ...]
    jacobian: tuple[tuple[float, ...], ...] | None
    inequalities: tuple[InequalityState, ...] = ()


class ClosureSystem(Protocol):
    """A model the closure solver can evaluate."""

    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        """Return residuals, an optional analytic Jacobian and all inequalities."""
        ...


@dataclass(frozen=True)
class SolverOptions:
    """Solver and audit controls."""

    audit: AuditOptions = field(default_factory=AuditOptions)
    max_iterations: int = 100
    max_active_changes: int = 20
    damping_initial: float = 1.0e-6
    damping_max: float = 1.0e12
    initial_active: tuple[int, ...] = ()


@dataclass(frozen=True)
class SolvedState:
    """A certified state returned by the solver."""

    x: tuple[float, ...]
    parameters: tuple[float, ...]
    active: tuple[bool, ...]
    certificate: ClosureCertificate
    iterations: int


class SolveErrorKind(Enum):
    """What kind of solve failed."""

    INVALID_INPUT = "invalid_input"
    SYSTEM_FAILURE = "system_failure"
    NOT_CONVERGED = "not_converged"
    REFUSED = "refused"
    ACTIVE_SET_EXHAUSTED = "active_set_exhausted"


class SolveError(Exception):
    """A failed solve, with any audit refusal it reached."""

    def __init__(
        self,
        kind: SolveErrorKind,
        message: str,
        refusal: ClosureRefusal | None = None,
        iterations: int = 0,
    ) -> None:
        super().__init__(message)
        self.kind: SolveErrorKind = kind
        self.message: str = message
        self.refusal: ClosureRefusal | None = refusal
        self.iterations: int = iterations


@dataclass(frozen=True)
class ContinuationOptions:
    """Continuation controls."""

    solver: SolverOptions = field(default_factory=SolverOptions)
    step: float = 0.1
    max_steps: int = 1000
    fold_singular_value: float = 1.0e-4


class ContinuationFailureKind(Enum):
    """Why a continuation stopped."""

    INVALID_INPUT = "invalid_input"
    SOLVE_FAILED = "solve_failed"
    FOLD = "fold"
    STEP_LIMIT = "step_limit"


class ContinuationFailure(Exception):
    """A continuation that did not reach its target."""

    def __init__(
        self,
        kind: ContinuationFailureKind,
        message: str,
        parameters: tuple[float, ...],
        last: SolvedState | None = None,
        error: SolveError | None = None,
    ) -> None:
        super().__init__(message)
        self.kind: ContinuationFailureKind = kind
        self.message: str = message
        self.parameters: tuple[float, ...] = parameters
        self.last: SolvedState | None = last
        self.error: SolveError | None = error


def _solve_linear(matrix: list[list[float]], rhs: list[float]) -> list[float] | None:
    size = len(rhs)
    if len(matrix) != size or any(len(row) != size for row in matrix):
        return None
    a = [row[:] for row in matrix]
    b = rhs[:]
    for column in range(size):
        pivot = max(range(column, size), key=lambda row: abs(a[row][column]))
        if abs(a[pivot][column]) <= 2.2250738585072014e-308:
            return None
        a[column], a[pivot] = a[pivot], a[column]
        b[column], b[pivot] = b[pivot], b[column]
        for row in range(column + 1, size):
            factor = a[row][column] / a[column][column]
            if factor == 0.0:
                continue
            for entry in range(column, size):
                a[row][entry] -= factor * a[column][entry]
            b[row] -= factor * b[column]
    solution = [0.0] * size
    for row in range(size - 1, -1, -1):
        total = b[row]
        for column in range(row + 1, size):
            total -= a[row][column] * solution[column]
        if abs(a[row][row]) <= 2.2250738585072014e-308:
            return None
        solution[row] = total / a[row][row]
    if not all(math.isfinite(value) for value in solution):
        return None
    return solution


def _max_abs(values: Sequence[float]) -> float:
    return max((abs(value) for value in values), default=0.0)


def _finite_difference_jacobian(
    declaration: ClosureDeclaration,
    system: ClosureSystem,
    x: Sequence[float],
    parameters: Sequence[float],
    active: Sequence[bool],
) -> list[list[float]]:
    equations = len(declaration.equations)
    variables = len(declaration.variables)
    jacobian = [[0.0] * variables for _ in range(equations)]
    for column in range(variables):
        step = 1.0e-6 * declaration.variables[column].scale
        plus = list(x)
        minus = list(x)
        plus[column] += step
        minus[column] -= step
        plus_eval = system.evaluate(plus, parameters, active)
        minus_eval = system.evaluate(minus, parameters, active)
        if len(plus_eval.residuals) != equations or len(minus_eval.residuals) != equations:
            raise SolveError(
                SolveErrorKind.SYSTEM_FAILURE,
                "a finite-difference perturbation changed the residual count",
            )
        for row in range(equations):
            jacobian[row][column] = (
                plus_eval.residuals[row].value - minus_eval.residuals[row].value
            ) / (2.0 * step)
    return jacobian


def _scaled_system(
    declaration: ClosureDeclaration,
    evaluation: SystemEvaluation,
    jacobian: Sequence[Sequence[float]],
    active: Sequence[bool],
) -> tuple[list[float], list[list[float]]]:
    equations = len(declaration.equations)
    variables = len(declaration.variables)
    if len(evaluation.residuals) != equations:
        raise SolveError(
            SolveErrorKind.SYSTEM_FAILURE,
            f"the system returned {len(evaluation.residuals)} residuals for {equations} equations",
        )
    if len(jacobian) != equations or any(len(row) != variables for row in jacobian):
        raise SolveError(
            SolveErrorKind.SYSTEM_FAILURE,
            "the system returned a Jacobian of the wrong shape",
        )
    if len(evaluation.inequalities) != len(declaration.inequalities):
        raise SolveError(
            SolveErrorKind.SYSTEM_FAILURE,
            "the system returned the wrong number of inequality states",
        )
    residuals: list[float] = []
    matrix: list[list[float]] = []
    for index, equation in enumerate(declaration.equations):
        residuals.append(evaluation.residuals[index].value / equation.scale)
        matrix.append(
            [
                jacobian[index][column] * variable.scale / equation.scale
                for column, variable in enumerate(declaration.variables)
            ]
        )
    for index, inequality in enumerate(declaration.inequalities):
        if not active[index]:
            continue
        state = evaluation.inequalities[index]
        residuals.append(state.value / inequality.scale)
        matrix.append(
            [
                state.gradient[column] * variable.scale / inequality.scale
                for column, variable in enumerate(declaration.variables)
            ]
        )
    return residuals, matrix


def _normal_step(
    jacobian: Sequence[Sequence[float]], residuals: Sequence[float], damping: float
) -> list[float] | None:
    variables = len(jacobian[0]) if jacobian else 0
    if variables == 0:
        return None
    normal = [[0.0] * variables for _ in range(variables)]
    rhs = [0.0] * variables
    for row, values in enumerate(jacobian):
        for left in range(variables):
            rhs[left] -= values[left] * residuals[row]
            for right in range(variables):
                normal[left][right] += values[left] * values[right]
    for index in range(variables):
        normal[index][index] += damping
    return _solve_linear(normal, rhs)


def _newton(
    declaration: ClosureDeclaration,
    system: ClosureSystem,
    x: list[float],
    parameters: Sequence[float],
    active: Sequence[bool],
    options: SolverOptions,
) -> tuple[SystemEvaluation, list[list[float]], int]:
    damping = options.damping_initial
    for iteration in range(options.max_iterations + 1):
        evaluation = system.evaluate(x, parameters, active)
        jacobian = (
            [list(row) for row in evaluation.jacobian]
            if evaluation.jacobian is not None
            else _finite_difference_jacobian(declaration, system, x, parameters, active)
        )
        residuals, matrix = _scaled_system(declaration, evaluation, jacobian, active)
        residual = _max_abs(residuals)
        if residual <= options.audit.residual_tolerance:
            return evaluation, jacobian, iteration
        if iteration == options.max_iterations:
            raise SolveError(
                SolveErrorKind.NOT_CONVERGED,
                f"Newton reached its iteration limit with scaled residual {residual}, above "
                f"{options.audit.residual_tolerance}",
                iterations=iteration,
            )
        merit = sum(value * value for value in residuals)
        accepted = False
        while damping <= options.damping_max:
            step = _normal_step(matrix, residuals, damping)
            if step is not None:
                candidate = [
                    float(value + step[index] * declaration.variables[index].scale)
                    for index, value in enumerate(x)
                ]
                candidate_eval = system.evaluate(candidate, parameters, active)
                candidate_jacobian = (
                    [list(row) for row in candidate_eval.jacobian]
                    if candidate_eval.jacobian is not None
                    else _finite_difference_jacobian(
                        declaration, system, candidate, parameters, active
                    )
                )
                candidate_residuals, _ = _scaled_system(
                    declaration, candidate_eval, candidate_jacobian, active
                )
                candidate_merit = sum(value * value for value in candidate_residuals)
                if (
                    candidate_merit < merit
                    or _max_abs(candidate_residuals) <= options.audit.residual_tolerance
                ):
                    x[:] = candidate
                    damping = max(damping * 0.3, 1.0e-12)
                    accepted = True
                    break
            damping *= 10.0
        if not accepted:
            raise SolveError(
                SolveErrorKind.NOT_CONVERGED,
                f"no damped step reduced the scaled residual from {residual} within damping "
                f"{options.damping_max}",
                iterations=iteration,
            )
    # claim-ok: test_newton_solves_a_nonlinear_square_system
    raise AssertionError("unreachable")


def _active_update(
    declaration: ClosureDeclaration,
    evaluation: SystemEvaluation,
    active: Sequence[bool],
    tolerance: float,
) -> int | None:
    to_add: tuple[int, float] | None = None
    to_remove: tuple[int, float] | None = None
    for index, inequality in enumerate(declaration.inequalities):
        state = evaluation.inequalities[index]
        scaled = state.value / inequality.scale
        if active[index]:
            if to_remove is not None:
                if state.multiplier < to_remove[1]:
                    to_remove = (index, state.multiplier)
            elif state.multiplier <= 0.0:
                to_remove = (index, state.multiplier)
        elif scaled > tolerance and (to_add is None or scaled > to_add[1]):
            to_add = (index, scaled)
    if to_add is not None:
        return to_add[0]
    return None if to_remove is None else to_remove[0]


def solve(
    declaration: ClosureDeclaration,
    system: ClosureSystem,
    initial: Sequence[float],
    parameters: Sequence[float],
    options: SolverOptions | None = None,
) -> SolvedState:
    """Solve and certify a closure calculation from an initial state."""
    controls = options if options is not None else SolverOptions()
    try:
        _validate_declaration(declaration)
    except ClosureRefusal as refusal:
        raise SolveError(
            SolveErrorKind.INVALID_INPUT, refusal.message, refusal=refusal
        ) from refusal
    if len(initial) != len(declaration.variables):
        raise SolveError(
            SolveErrorKind.INVALID_INPUT,
            f"initial state has {len(initial)} entries for {len(declaration.variables)} variables",
        )
    if len(parameters) != len(declaration.parameters):
        raise SolveError(
            SolveErrorKind.INVALID_INPUT,
            f"{len(parameters)} parameter values for {len(declaration.parameters)} declared "
            "parameters",
        )
    active = [False] * len(declaration.inequalities)
    for index in controls.initial_active:
        if index >= len(active):
            raise SolveError(
                SolveErrorKind.INVALID_INPUT,
                f"initial active index {index} is outside {len(active)} inequalities",
            )
        active[index] = True
    x = list(initial)
    parameter_list = list(parameters)
    iterations = 0
    for _ in range(controls.max_active_changes + 1):
        evaluation, jacobian, spent = _newton(
            declaration, system, x, parameter_list, active, controls
        )
        iterations += spent
        final_evaluation = Evaluation(
            x=tuple(x),
            residuals=evaluation.residuals,
            jacobian=tuple(tuple(row) for row in jacobian),
            inequalities=evaluation.inequalities,
            termination=Termination.CONVERGED,
            branch=declaration.branch,
        )
        try:
            certificate = certify(declaration, final_evaluation, controls.audit)
        except ClosureRefusal as refusal:
            update = _active_update(
                declaration, evaluation, active, controls.audit.residual_tolerance
            )
            if update is None:
                raise SolveError(
                    SolveErrorKind.REFUSED,
                    refusal.message,
                    refusal=refusal,
                    iterations=iterations,
                ) from refusal
            active[update] = not active[update]
            continue
        return SolvedState(
            x=tuple(x),
            parameters=tuple(parameter_list),
            active=tuple(active),
            certificate=certificate,
            iterations=iterations,
        )
    raise SolveError(
        SolveErrorKind.ACTIVE_SET_EXHAUSTED,
        f"the active set did not settle in {controls.max_active_changes} changes",
        iterations=iterations,
    )


def _smallest_singular(state: SolvedState) -> float:
    values = state.certificate.diagnostics.singular_values
    return values[-1] if values else 0.0


def _is_fold(error: SolveError) -> bool:
    refusal = error.refusal
    return (
        refusal is not None
        and refusal.code is RefusalCode.DEGREE_OF_FREEDOM_MISMATCH
        and refusal.diagnostics is not None
        and refusal.diagnostics.dof > 0
    )


def continue_parameter(
    declaration: ClosureDeclaration,
    system: ClosureSystem,
    initial_x: Sequence[float],
    start_parameters: Sequence[float],
    parameter_index: int,
    target: float,
    options: ContinuationOptions | None = None,
) -> tuple[SolvedState, ...]:
    """Trace a certified solution as one parameter changes."""
    controls = options if options is not None else ContinuationOptions()
    start_params = tuple(start_parameters)
    if (
        parameter_index < 0
        or parameter_index >= len(declaration.parameters)
        or len(start_params) != len(declaration.parameters)
    ):
        raise ContinuationFailure(
            ContinuationFailureKind.INVALID_INPUT,
            f"parameter index {parameter_index} is outside {len(declaration.parameters)} "
            "parameters, or the value count disagrees",
            start_params,
        )
    if not math.isfinite(controls.step) or controls.step <= 0.0:
        raise ContinuationFailure(
            ContinuationFailureKind.INVALID_INPUT,
            f"continuation step {controls.step} is not a positive finite number",
            start_params,
        )
    if not math.isfinite(target) or not math.isfinite(start_params[parameter_index]):
        raise ContinuationFailure(
            ContinuationFailureKind.INVALID_INPUT,
            "continuation target and start parameter must be finite",
            start_params,
        )
    try:
        current = solve(declaration, system, initial_x, start_params, controls.solver)
    except SolveError as failure:
        raise ContinuationFailure(
            ContinuationFailureKind.SOLVE_FAILED,
            failure.message,
            start_params,
            error=failure,
        ) from failure
    if _smallest_singular(current) <= controls.fold_singular_value:
        raise ContinuationFailure(
            ContinuationFailureKind.FOLD,
            f"the start state has scaled singular value {_smallest_singular(current)} at or "
            f"below the fold threshold {controls.fold_singular_value}",
            current.parameters,
            last=current,
        )
    states = [current]
    start_value = start_params[parameter_index]
    if target == start_value:
        return tuple(states)
    direction = 1.0 if target > start_value else -1.0
    for _ in range(controls.max_steps):
        remaining = abs(target - current.parameters[parameter_index])
        if remaining == 0.0:
            return tuple(states)
        final_step = remaining <= controls.step
        parameters = list(current.parameters)
        parameters[parameter_index] = (
            target
            if final_step
            else current.parameters[parameter_index] + direction * controls.step
        )
        step_solver = SolverOptions(
            audit=controls.solver.audit,
            max_iterations=controls.solver.max_iterations,
            max_active_changes=controls.solver.max_active_changes,
            damping_initial=controls.solver.damping_initial,
            damping_max=controls.solver.damping_max,
            initial_active=tuple(index for index, flag in enumerate(current.active) if flag),
        )
        try:
            state = solve(declaration, system, current.x, parameters, step_solver)
        except SolveError as failure:
            raise ContinuationFailure(
                ContinuationFailureKind.FOLD
                if _is_fold(failure)
                else ContinuationFailureKind.SOLVE_FAILED,
                failure.message,
                tuple(parameters),
                last=current,
                error=failure,
            ) from failure
        singular = _smallest_singular(state)
        if singular <= controls.fold_singular_value:
            raise ContinuationFailure(
                ContinuationFailureKind.FOLD,
                f"the solution at the fold has scaled singular value {singular}, at or below "
                f"{controls.fold_singular_value}",
                tuple(parameters),
                last=state,
            )
        states.append(state)
        current = state
        if final_step:
            return tuple(states)
    raise ContinuationFailure(
        ContinuationFailureKind.STEP_LIMIT,
        f"continuation did not reach {target} in {controls.max_steps} steps",
        current.parameters,
        last=current,
    )


def sensitivity(
    declaration: ClosureDeclaration,
    system: ClosureSystem,
    solved: SolvedState,
) -> tuple[tuple[float, ...], ...]:
    """The derivative of the certified state with respect to every parameter."""
    active = tuple(index for index, flag in enumerate(solved.active) if flag)
    evaluation = system.evaluate(solved.x, solved.parameters, solved.active)
    if len(evaluation.residuals) != len(declaration.equations):
        raise SolveError(
            SolveErrorKind.SYSTEM_FAILURE,
            f"the system returned {len(evaluation.residuals)} residuals for "
            f"{len(declaration.equations)} equations",
        )
    jacobian = (
        [list(row) for row in evaluation.jacobian]
        if evaluation.jacobian is not None
        else _finite_difference_jacobian(
            declaration, system, solved.x, solved.parameters, solved.active
        )
    )
    _, matrix = _scaled_system(declaration, evaluation, jacobian, solved.active)
    variables = len(declaration.variables)
    parameters = len(declaration.parameters)
    if not matrix or variables == 0:
        raise SolveError(
            SolveErrorKind.INVALID_INPUT,
            "sensitivity needs a declared system with variables and equations",
        )
    normal = [[0.0] * variables for _ in range(variables)]
    for matrix_row in matrix:
        for left_index in range(variables):
            for right_index in range(variables):
                normal[left_index][right_index] += matrix_row[left_index] * matrix_row[right_index]
    result = [[0.0] * parameters for _ in range(variables)]
    for parameter in range(parameters):
        scale = declaration.parameters[parameter].scale
        step = 1.0e-6 * scale
        plus = list(solved.parameters)
        minus = list(solved.parameters)
        plus[parameter] += step
        minus[parameter] -= step
        plus_eval = system.evaluate(solved.x, plus, solved.active)
        minus_eval = system.evaluate(solved.x, minus, solved.active)
        if (
            len(plus_eval.residuals) != len(declaration.equations)
            or len(minus_eval.residuals) != len(declaration.equations)
            or len(plus_eval.inequalities) != len(declaration.inequalities)
            or len(minus_eval.inequalities) != len(declaration.inequalities)
        ):
            raise SolveError(
                SolveErrorKind.SYSTEM_FAILURE,
                "a parameter perturbation changed the system shape",
            )
        derivative: list[float] = []
        for index, equation in enumerate(declaration.equations):
            value = (plus_eval.residuals[index].value - minus_eval.residuals[index].value) / (
                2.0 * step
            )
            derivative.append(value * scale / equation.scale)
        for index in active:
            inequality = declaration.inequalities[index]
            value = (plus_eval.inequalities[index].value - minus_eval.inequalities[index].value) / (
                2.0 * step
            )
            derivative.append(value * scale / inequality.scale)
        rhs = [0.0] * variables
        for matrix_index, matrix_values in enumerate(matrix):
            for column_index, matrix_value in enumerate(matrix_values):
                rhs[column_index] -= matrix_value * derivative[matrix_index]
        solution = _solve_linear(normal, rhs)
        if solution is None:
            raise SolveError(
                SolveErrorKind.REFUSED,
                f"the scaled Jacobian is singular; parameter {parameter} has no implicit "
                "derivative",
            )
        for variable_index, derivative_value in enumerate(solution):
            result[variable_index][parameter] = (
                derivative_value * declaration.variables[variable_index].scale / scale
            )
    return tuple(tuple(row) for row in result)


__all__ = [
    "AuditOptions",
    "ClosureCertificate",
    "ClosureDeclaration",
    "ClosureDiagnostics",
    "ClosureRefusal",
    "ClosureSystem",
    "ContinuationFailure",
    "ContinuationFailureKind",
    "ContinuationOptions",
    "Domain",
    "Equation",
    "Evaluation",
    "Inequality",
    "InequalityKind",
    "InequalityState",
    "Parameter",
    "RefusalCode",
    "Residual",
    "SolveError",
    "SolveErrorKind",
    "SolvedState",
    "SolverOptions",
    "SystemEvaluation",
    "Termination",
    "Variable",
    "certify",
    "continue_parameter",
    "sensitivity",
    "solve",
]
