"""The reactive-electrolyte reference contract.

This is the Python mirror of ``crates/azoth-reactions/src/electrolyte_contract`` and the
first case study of ``docs/src/calculus/closure.md``. It is an explicit azoth extension,
not a NeqSim port. The existing ``reactions.reactive_tp_flash`` port is unchanged.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass
from enum import Enum

from azoth.closure import (
    ClosureCertificate,
    ClosureDeclaration,
    ClosureSystem,
    Equation,
    Residual,
    SolverOptions,
    SystemEvaluation,
    Variable,
    solve,
)
from azoth.core.errors import InvalidInputError
from azoth.eos.components import furst_mixture_of
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.reactions.reference import _tables
from azoth.reactions.reference._rand_solver import (
    R_GAS,
    ThermoData,
    standard_potentials,
)

TPD_UNSTABLE_THRESHOLD = -1.0e-8
"""The trial distance below which a trial phase proves instability."""


class PhaseKind(Enum):
    """A phase type in the reference calculation."""

    GAS = "gas"
    AQUEOUS = "aqueous"

    @property
    def label(self) -> str:
        """The label the certificate and phase state carry."""
        return self.value


class ElectrolyteModel:
    """A thermodynamic phase model admitted to the contract."""

    def name(self) -> str:
        raise NotImplementedError

    def admits(self, phase: PhaseKind, component: str) -> bool:
        charge = _tables.ionic_charge(component)
        if charge is None:
            raise InvalidInputError("components", f"no databank row for `{component}`")
        return not (phase is PhaseKind.GAS and charge != 0.0)

    def phase_state(
        self,
        phase: PhaseKind,
        components: Sequence[str],
        temperature: float,
        pressure: float,
        x: Sequence[float],
    ) -> ElectrolytePhaseState:
        raise NotImplementedError

    def reference_ln_phi(
        self,
        components: Sequence[str],
        is_ion: Sequence[bool],
        temperature: float,
        pressure: float,
    ) -> tuple[float, ...]:
        raise NotImplementedError

    def standard_potentials(
        self,
        components: Sequence[str],
        is_ion: Sequence[bool],
        temperature: float,
        pressure: float,
    ) -> tuple[float, ...]:
        raise NotImplementedError


@dataclass(frozen=True)
class ElectrolytePhaseState:
    """One phase's complete state from a single model evaluation."""

    ln_phi: tuple[float, ...]
    z_factor: float
    molar_volume: float
    h_departure_rt: float | None
    s_departure_r: float | None
    cp_departure_r: float | None


def _formation_data(
    components: Sequence[str], cp: Sequence[tuple[float, ...]] | None
) -> list[ThermoData]:
    out: list[ThermoData] = []
    for index, name in enumerate(components):
        formation = _tables.formation_properties(name)
        if formation is None:
            raise InvalidInputError(
                "components",
                f"the component databank carries no formation row for `{name}`",
            )
        coefficients = (0.0, 0.0, 0.0, 0.0, 0.0) if cp is None else cp[index]
        out.append(
            ThermoData(
                enthalpy_of_formation=formation.enthalpy_of_formation,
                absolute_entropy=formation.absolute_entropy,
                gibbs_energy_of_formation=formation.gibbs_energy_of_formation,
                cp=tuple(coefficients),  # type: ignore[arg-type]
            )
        )
    return out


def _potentials(
    data: Sequence[ThermoData],
    is_ion: Sequence[bool],
    temperature: float,
    pressure: float,
    references: Sequence[float],
) -> tuple[float, ...]:
    neutral = standard_potentials(list(data), temperature, pressure / 1.0e5)
    values: list[float] = []
    rt = R_GAS * temperature
    for index, entry in enumerate(data):
        if is_ion[index]:
            values.append(entry.gibbs_energy_of_formation / rt - references[index])
        else:
            values.append(neutral[index])
    return tuple(values)


class FurstElectrolyteModel(ElectrolyteModel):
    """The Fürst electrolyte model, with the gas phase admitting no ions."""

    def name(self) -> str:
        return "eos.furst_electrolyte_phase"

    def phase_state(
        self,
        phase: PhaseKind,
        components: Sequence[str],
        temperature: float,
        pressure: float,
        x: Sequence[float],
    ) -> ElectrolytePhaseState:
        total = sum(x)
        if abs(total - 1.0) > 1.0e-9:
            raise InvalidInputError(
                "x",
                f"the mole fractions sum to {total}, not to one",
            )
        fluid, _ = furst_mixture_of(list(components))
        reduced = reduced_parameters(fluid, temperature, pressure)
        state = phase_state(
            reduced,
            fluid.effective_kij(reduced.t_kelvin),
            list(x),
            liquid=phase is PhaseKind.AQUEOUS,
        )
        return ElectrolytePhaseState(
            ln_phi=tuple(state.ln_phi),
            z_factor=state.z,
            molar_volume=state.z * R_GAS * temperature / pressure,
            h_departure_rt=state.h_dep_rt,
            s_departure_r=state.s_dep_r,
            cp_departure_r=None,
        )

    def reference_ln_phi(
        self,
        components: Sequence[str],
        is_ion: Sequence[bool],
        temperature: float,
        pressure: float,
    ) -> tuple[float, ...]:
        lowered = [name.lower() for name in components]
        solvent = next((i for i, name in enumerate(lowered) if name == "water"), None)
        if solvent is None:
            raise InvalidInputError(
                "components",
                "a charged feed needs a water solvent for the infinite-dilution reference",
            )
        dilute = 1.0e-10
        solvent_moles = 10.0
        total = dilute + solvent_moles
        references = [0.0] * len(components)
        for index, component in enumerate(components):
            if not is_ion[index]:
                continue
            pair = [component, components[solvent]]
            fractions = [dilute / total, solvent_moles / total]
            state = self.phase_state(PhaseKind.AQUEOUS, pair, temperature, pressure, fractions)
            references[index] = state.ln_phi[0]
        return tuple(references)

    def standard_potentials(
        self,
        components: Sequence[str],
        is_ion: Sequence[bool],
        temperature: float,
        pressure: float,
    ) -> tuple[float, ...]:
        _, ideal = furst_mixture_of(list(components))
        cp = [
            (ideal.cp_a[i], ideal.cp_b[i], ideal.cp_c[i], ideal.cp_d[i], ideal.cp_e[i])
            for i in range(len(components))
        ]
        data = _formation_data(components, cp)
        references = self.reference_ln_phi(components, is_ion, temperature, pressure)
        return _potentials(data, is_ion, temperature, pressure, references)


class IdealElectrolyteModel(ElectrolyteModel):
    """An ideal electrolyte fixture for proving the contract's algebra."""

    def name(self) -> str:
        return "ideal-electrolyte-fixture"

    def phase_state(
        self,
        _phase: PhaseKind,
        components: Sequence[str],
        temperature: float,
        pressure: float,
        _x: Sequence[float],
    ) -> ElectrolytePhaseState:
        return ElectrolytePhaseState(
            ln_phi=tuple(0.0 for _ in components),
            z_factor=1.0,
            molar_volume=R_GAS * temperature / pressure,
            h_departure_rt=0.0,
            s_departure_r=0.0,
            cp_departure_r=None,
        )

    def reference_ln_phi(
        self,
        components: Sequence[str],
        _is_ion: Sequence[bool],
        _temperature: float,
        _pressure: float,
    ) -> tuple[float, ...]:
        return tuple(0.0 for _ in components)

    def standard_potentials(
        self,
        components: Sequence[str],
        is_ion: Sequence[bool],
        temperature: float,
        pressure: float,
    ) -> tuple[float, ...]:
        data = _formation_data(components, None)
        references = tuple(0.0 for _ in components)
        return _potentials(data, is_ion, temperature, pressure, references)


class ContractFailure(Exception):
    """A failure of the reactive contract."""

    def __init__(
        self,
        message: str,
        solve_error: Exception | None = None,
    ) -> None:
        super().__init__(message)
        self.message = message
        self.solve_error = solve_error


def _independent_rows(matrix: Sequence[Sequence[float]]) -> list[int]:
    basis: list[list[float]] = []
    keep: list[int] = []
    for index, row in enumerate(matrix):
        original = math.sqrt(sum(value * value for value in row))
        if original == 0.0:
            continue
        candidate = list(row)
        for held in basis:
            projection = sum(a * b for a, b in zip(candidate, held, strict=True))
            candidate = [a - projection * b for a, b in zip(candidate, held, strict=True)]
        norm = math.sqrt(sum(value * value for value in candidate))
        if norm > 1.0e-9 * original:
            basis.append([value / norm for value in candidate])
            keep.append(index)
    return keep


def _formula_matrix(
    components: Sequence[str],
) -> tuple[list[str], list[list[float]], bool]:
    element_names: list[str] = []
    per_component: list[tuple[tuple[str, float], ...]] = []
    charges: list[float] = []
    has_ions = False
    for name in components:
        charge = _tables.ionic_charge(name)
        if charge is None:
            raise InvalidInputError("components", f"the component databank has no row for `{name}`")
        charges.append(charge)
        if charge != 0.0:
            has_ions = True
        composed = _tables.element_composition(name)
        pairs = composed if composed is not None else ((f"Pseudo_{name}", 1.0),)
        for element, _count in pairs:
            if element not in element_names:
                element_names.append(element)
        per_component.append(pairs)
    if has_ions:
        element_names.append("Charge")
    matrix = [[0.0] * len(components) for _ in element_names]
    for column, pairs in enumerate(per_component):
        for element, count in pairs:
            matrix[element_names.index(element)][column] = count
    if has_ions:
        for column, charge in enumerate(charges):
            matrix[len(element_names) - 1][column] = charge
    return element_names, matrix, has_ions


@dataclass(frozen=True)
class ReactivePhaseRow:
    """One phase row of a certified reactive state."""

    kind: PhaseKind
    label: str
    phase_fraction: float
    moles: tuple[float, ...]
    composition: tuple[float, ...]
    state: ElectrolytePhaseState


@dataclass(frozen=True)
class ReactiveTpState:
    """A certified fixed-phase reactive TP state."""

    model_name: str
    phases: tuple[ReactivePhaseRow, ...]
    element_names: tuple[str, ...]
    element_potentials: tuple[float, ...]
    element_residual_max: float
    charge_residual: float | None
    gibbs_energy_rt: float
    certificate: ClosureCertificate
    iterations: int


@dataclass
class ReactiveTpProblem:
    """One fixed-phase reactive TP problem."""

    model: ElectrolyteModel
    components: tuple[str, ...]
    feed_moles: tuple[float, ...]
    temperature: float
    pressure: float
    phases: tuple[PhaseKind, ...]
    a_matrix: list[list[float]]
    element_names: list[str]
    has_ionic_species: bool
    charge_row: tuple[list[float], float] | None
    b: list[float]
    is_ion: list[bool]
    g0: tuple[float, ...]
    admitted: list[list[int]]
    phase_offsets: list[int]
    lambda_offset: int
    declaration: ClosureDeclaration

    @classmethod
    def build(
        cls,
        model: ElectrolyteModel,
        components: Sequence[str],
        feed_moles: Sequence[float],
        temperature: float,
        pressure: float,
        phases: Sequence[PhaseKind],
    ) -> ReactiveTpProblem:
        if not components:
            raise InvalidInputError(
                "components", "a reactive TP problem needs at least one component"
            )
        if len(feed_moles) != len(components):
            raise InvalidInputError(
                "moles",
                f"{len(feed_moles)} feed amounts for {len(components)} components",
            )
        if not (
            math.isfinite(temperature)
            and temperature > 0.0
            and math.isfinite(pressure)
            and pressure > 0.0
        ):
            raise InvalidInputError("T", "temperature and pressure must be positive and finite")
        total_moles = sum(feed_moles)
        if total_moles <= 0.0:
            raise InvalidInputError("moles", "the feed holds no moles")
        if not phases:
            raise InvalidInputError(
                "phases", "a reactive TP problem declares at least one present phase"
            )
        all_elements, all_matrix, has_ions = _formula_matrix(components)
        full_b = [sum(a * n for a, n in zip(row, feed_moles, strict=True)) for row in all_matrix]
        keep = _independent_rows(all_matrix)
        a_matrix = [all_matrix[index] for index in keep]
        element_names = [all_elements[index] for index in keep]
        b = [full_b[index] for index in keep]
        charge_row = (all_matrix[-1], full_b[-1]) if has_ions else None
        is_ion = [(_tables.ionic_charge(name) or 0.0) != 0.0 for name in components]
        if any(is_ion) and PhaseKind.AQUEOUS not in phases:
            raise InvalidInputError(
                "phases",
                "a charged feed needs an aqueous phase; a gas phase does not admit ions",
            )
        g0 = model.standard_potentials(components, is_ion, temperature, pressure)
        admitted: list[list[int]] = []
        phase_offsets: list[int] = []
        variables: list[Variable] = []
        equations: list[Equation] = []
        offset = 0
        for phase in phases:
            phase_offsets.append(offset)
            admitted_phase = [
                index
                for index, component in enumerate(components)
                if model.admits(phase, component)
            ]
            if not admitted_phase:
                raise InvalidInputError("phases", f"the {phase.label} phase admits no component")
            for index in admitted_phase:
                name = f"ln_n_{phase.label}_{components[index]}"
                variables.append(Variable(name=name, unit="1", scale=1.0))
                equations.append(
                    Equation(
                        name=f"mu_{phase.label}_{components[index]}",
                        unit="1",
                        scale=1.0,
                    )
                )
                offset += 1
            admitted.append(admitted_phase)
        lambda_offset = offset
        for element_index, element in enumerate(element_names):
            variables.append(Variable(name=f"lambda_{element}", unit="1", scale=1.0))
            largest_term = max(
                (
                    abs(coefficient * amount)
                    for coefficient, amount in zip(a_matrix[element_index], feed_moles, strict=True)
                ),
                default=0.0,
            )
            scale = max(abs(b[element_index]), largest_term, 1.0e-12)
            equations.append(Equation(name=f"balance_{element}", unit="mol", scale=scale))
        declaration = ClosureDeclaration(
            name=f"reactive_tp[{len(phases)} phases]",
            variables=tuple(variables),
            equations=tuple(equations),
            declared_dof=0,
        )
        return cls(
            model=model,
            components=tuple(components),
            feed_moles=tuple(feed_moles),
            temperature=temperature,
            pressure=pressure,
            phases=tuple(phases),
            a_matrix=a_matrix,
            element_names=element_names,
            has_ionic_species=has_ions,
            charge_row=charge_row,
            b=b,
            is_ion=is_ion,
            g0=g0,
            admitted=admitted,
            phase_offsets=phase_offsets,
            lambda_offset=lambda_offset,
            declaration=declaration,
        )

    def initial_state(self, phase_fractions: Sequence[float]) -> tuple[float, ...]:
        if len(phase_fractions) != len(self.phases):
            raise InvalidInputError(
                "phase_fractions",
                f"{len(phase_fractions)} phase fractions for {len(self.phases)} phases",
            )
        total = sum(phase_fractions)
        if not (math.isfinite(total) and total > 0.0):
            raise InvalidInputError(
                "phase_fractions", "phase fractions must have a positive finite sum"
            )
        amounts = [[0.0] * len(self.components) for _ in self.phases]
        for phase, admitted in enumerate(self.admitted):
            beta = phase_fractions[phase] / total
            for component in admitted:
                amounts[phase][component] = beta * self.feed_moles[component]
        return self.initial_state_from_amounts(amounts)

    def initial_state_from_amounts(self, amounts: Sequence[Sequence[float]]) -> tuple[float, ...]:
        if len(amounts) != len(self.phases):
            raise InvalidInputError(
                "amounts", f"{len(amounts)} phase rows for {len(self.phases)} phases"
            )
        total: float = sum(self.feed_moles)
        floor = 1.0e-20 * max(total, 1.0)
        x = [0.0] * len(self.declaration.variables)
        rows: list[list[float]] = []
        for phase, admitted in enumerate(self.admitted):
            if len(amounts[phase]) != len(self.components):
                raise InvalidInputError(
                    "amounts",
                    f"phase {phase} has {len(amounts[phase])} entries for "
                    f"{len(self.components)} components",
                )
            row = [0.0] * len(self.components)
            offset = self.phase_offsets[phase]
            for position, component in enumerate(admitted):
                amount = amounts[phase][component]
                if not math.isfinite(amount) or amount <= 0.0:
                    raise InvalidInputError(
                        "amounts",
                        f"the {self.phases[phase].label} phase guess for "
                        f"`{self.components[component]}` is not positive: {amount}",
                    )
                value = max(amount, floor)
                row[component] = value
                x[offset + position] = math.log(value)
            rows.append(row)
        reference = next(
            (i for i, phase in enumerate(self.phases) if phase is PhaseKind.AQUEOUS),
            0,
        )
        total_phase = sum(rows[reference])
        composition = [value / total_phase for value in rows[reference]]
        state = self.model.phase_state(
            self.phases[reference],
            self.components,
            self.temperature,
            self.pressure,
            composition,
        )
        basis_rows: list[list[float]] = []
        rhs: list[float] = []
        for component in self.admitted[reference]:
            basis_rows.append([row[component] for row in self.a_matrix])
            rhs.append(
                self.g0[component] + math.log(composition[component]) + state.ln_phi[component]
            )
        lambdas = _least_squares(basis_rows, rhs)
        x[self.lambda_offset :] = lambdas
        return tuple(x)

    def residual_values(self, x: Sequence[float]) -> tuple[float, ...]:
        evaluated = _evaluate_state(self, x)
        return tuple(row.value for row in evaluated.residuals)

    def solve(
        self, phase_fractions: Sequence[float], options: SolverOptions | None = None
    ) -> ReactiveTpState:
        initial = self.initial_state(phase_fractions)
        return self.solve_from_state(initial, options)

    def solve_from_state(
        self, initial: Sequence[float], options: SolverOptions | None = None
    ) -> ReactiveTpState:
        system = _TpSystem(self)
        try:
            solved = solve(
                self.declaration,
                system,
                initial,
                (),
                options if options is not None else SolverOptions(),
            )
        except Exception as error:  # the closure solver's own failure carries the detail
            raise ContractFailure(str(error), error) from error
        return self._finish(solved)

    def _finish(self, solved: object) -> ReactiveTpState:
        from azoth.closure import SolvedState

        if not isinstance(solved, SolvedState):
            raise ContractFailure("the closure solver returned an unexpected state")
        evaluated = _evaluate_state(self, solved.x)
        balance_rows = evaluated.residuals[self.lambda_offset :]
        element_residual_max = max((abs(row.value) for row in balance_rows), default=0.0)
        charge_residual: float | None = None
        if self.charge_row is not None:
            coefficients, inventory = self.charge_row
            present = sum(
                coefficients[component] * sum(phase[component] for phase in evaluated.amounts)
                for component in range(len(self.components))
            )
            charge_residual = abs(present - inventory)
        total = sum(sum(row) for row in evaluated.amounts)
        rows: list[ReactivePhaseRow] = []
        for index, kind in enumerate(self.phases):
            phase_total = sum(evaluated.amounts[index])
            rows.append(
                ReactivePhaseRow(
                    kind=kind,
                    label=kind.label,
                    phase_fraction=phase_total / total,
                    moles=tuple(evaluated.amounts[index]),
                    composition=tuple(evaluated.composition[index]),
                    state=evaluated.phase_states[index],
                )
            )
        return ReactiveTpState(
            model_name=self.model.name(),
            phases=tuple(rows),
            element_names=tuple(self.element_names),
            element_potentials=tuple(evaluated.lambda_values),
            element_residual_max=element_residual_max,
            charge_residual=charge_residual,
            gibbs_energy_rt=evaluated.gibbs_energy_rt,
            certificate=solved.certificate,
            iterations=solved.iterations,
        )


def _least_squares(rows: Sequence[Sequence[float]], rhs: Sequence[float]) -> list[float]:
    if not rows:
        return []
    columns = len(rows[0])
    normal = [[0.0] * columns for _ in range(columns)]
    system_rhs = [0.0] * columns
    for row, value in zip(rows, rhs, strict=True):
        for left in range(columns):
            system_rhs[left] += row[left] * value
            for right in range(columns):
                normal[left][right] += row[left] * row[right]
    solution = _solve_linear(normal, system_rhs)
    return solution if solution is not None else [0.0] * columns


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
    return solution if all(math.isfinite(value) for value in solution) else None


@dataclass
class _EvaluatedState:
    amounts: list[list[float]]
    composition: list[list[float]]
    phase_states: list[ElectrolytePhaseState]
    lambda_values: list[float]
    residuals: list[Residual]
    gibbs_energy_rt: float


def _evaluate_state(problem: ReactiveTpProblem, x: Sequence[float]) -> _EvaluatedState:
    elements = len(problem.element_names)
    variables = len(problem.declaration.variables)
    if len(x) != variables:
        raise ContractFailure(f"state has {len(x)} entries for {variables} variables")
    lambda_values = list(x[problem.lambda_offset :])
    amounts = [[0.0] * len(problem.components) for _ in problem.phases]
    for phase, admitted in enumerate(problem.admitted):
        offset = problem.phase_offsets[phase]
        for position, component in enumerate(admitted):
            exponent = x[offset + position]
            if not math.isfinite(exponent) or exponent > 700.0:
                raise ContractFailure(
                    f"log amount {exponent} for component "
                    f"`{problem.components[component]}` is not finite or is too large"
                )
            amount = math.exp(exponent)
            if amount <= 0.0:
                raise ContractFailure(
                    f"log amount {exponent} underflowed for `{problem.components[component]}`"
                )
            amounts[phase][component] = amount
    composition = [[0.0] * len(problem.components) for _ in problem.phases]
    phase_states: list[ElectrolytePhaseState] = []
    residuals = [Residual(value=0.0, unit="1") for _ in range(variables)]
    gibbs = 0.0
    for phase, kind in enumerate(problem.phases):
        total = sum(amounts[phase])
        if not (math.isfinite(total) and total > 0.0):
            raise ContractFailure(f"phase {kind.label} has no positive total amount")
        for component in range(len(problem.components)):
            composition[phase][component] = amounts[phase][component] / total
        state = problem.model.phase_state(
            kind,
            problem.components,
            problem.temperature,
            problem.pressure,
            composition[phase],
        )
        offset = problem.phase_offsets[phase]
        for position, component in enumerate(problem.admitted[phase]):
            fraction = composition[phase][component]
            if fraction <= 0.0:
                raise ContractFailure(
                    f"component `{problem.components[component]}` has zero composition "
                    f"in the {kind.label} phase"
                )
            mu = problem.g0[component] + math.log(fraction) + state.ln_phi[component]
            projected = sum(
                problem.a_matrix[element][component] * lambda_values[element]
                for element in range(elements)
            )
            residuals[offset + position] = Residual(value=mu - projected, unit="1")
            gibbs += amounts[phase][component] * mu
        phase_states.append(state)
    balance_offset = problem.lambda_offset
    for element in range(elements):
        present = sum(
            problem.a_matrix[element][component] * amounts[phase][component]
            for phase in range(len(problem.phases))
            for component in problem.admitted[phase]
        )
        residuals[balance_offset + element] = Residual(
            value=present - problem.b[element], unit="mol"
        )
    return _EvaluatedState(
        amounts=amounts,
        composition=composition,
        phase_states=phase_states,
        lambda_values=lambda_values,
        residuals=residuals,
        gibbs_energy_rt=gibbs,
    )


class _TpSystem(ClosureSystem):
    def __init__(self, problem: ReactiveTpProblem) -> None:
        self.problem = problem

    def evaluate(
        self,
        x: Sequence[float],
        _parameters: Sequence[float],
        _active: Sequence[bool],
    ) -> SystemEvaluation:
        evaluated = _evaluate_state(self.problem, x)
        return SystemEvaluation(
            residuals=tuple(evaluated.residuals), jacobian=None, inequalities=()
        )


def query_phase_state(problem: ReactiveTpProblem, row: ReactivePhaseRow) -> ElectrolytePhaseState:
    """Re-evaluate a reported phase row with the model."""
    return problem.model.phase_state(
        row.kind,
        problem.components,
        problem.temperature,
        problem.pressure,
        row.composition,
    )


def verify_reported_state(problem: ReactiveTpProblem, state: ReactiveTpState) -> None:
    """Check that every phase property is reproduced by a fresh evaluation."""
    for row in state.phases:
        fresh = query_phase_state(problem, row)
        if fresh != row.state:
            raise InvalidInputError(
                "phase_state",
                f"fresh evaluation of the {row.label} phase disagrees with the carried state",
            )


@dataclass(frozen=True)
class StabilityTrial:
    """One converged trial-phase stationary state."""

    phase: PhaseKind
    tpd: float
    composition: tuple[float, ...]
    state: ElectrolytePhaseState
    certificate: ClosureCertificate
    iterations: int


@dataclass(frozen=True)
class StabilityReport:
    """The result of testing one trial-phase type from a set of seeds."""

    phase: PhaseKind
    trials: tuple[StabilityTrial, ...]
    minimum_tpd: float | None
    unstable: bool
    threshold: float
    failed_seeds: int


class _TrialSystem(ClosureSystem):
    def __init__(
        self,
        problem: ReactiveTpProblem,
        phase: PhaseKind,
        admitted: Sequence[int],
        lambda_values: Sequence[float],
    ) -> None:
        self.problem = problem
        self.phase = phase
        self.admitted = admitted
        self.lambda_values = lambda_values

    def evaluate(
        self,
        x: Sequence[float],
        _parameters: Sequence[float],
        _active: Sequence[bool],
    ) -> SystemEvaluation:
        count = len(self.admitted)
        if len(x) != count + 1:
            raise ContractFailure(f"trial state has {len(x)} entries for {count + 1} unknowns")
        amounts: list[float] = []
        for value in x[:count]:
            if not math.isfinite(value) or value > 700.0:
                raise ContractFailure(f"trial log amount {value} is not finite or too large")
            amount = math.exp(value)
            if amount <= 0.0:
                raise ContractFailure(f"trial log amount {value} underflowed")
            amounts.append(amount)
        total = sum(amounts)
        composition = [0.0] * len(self.problem.components)
        for position, component in enumerate(self.admitted):
            composition[component] = amounts[position] / total
        state = self.problem.model.phase_state(
            self.phase,
            self.problem.components,
            self.problem.temperature,
            self.problem.pressure,
            composition,
        )
        c = x[count]
        residuals: list[Residual] = []
        for component in self.admitted:
            fraction = composition[component]
            mu = self.problem.g0[component] + math.log(fraction) + state.ln_phi[component]
            projected = sum(
                self.problem.a_matrix[element][component] * self.lambda_values[element]
                for element in range(len(self.problem.element_names))
            )
            residuals.append(Residual(value=mu - projected - c, unit="1"))
        residuals.append(Residual(value=total - 1.0, unit="1"))
        return SystemEvaluation(residuals=tuple(residuals), jacobian=None, inequalities=())


def _trial_declaration(
    problem: ReactiveTpProblem, phase: PhaseKind, admitted: Sequence[int]
) -> ClosureDeclaration:
    variables = [
        Variable(
            name=f"ln_y_{phase.label}_{problem.components[component]}",
            unit="1",
            scale=1.0,
        )
        for component in admitted
    ]
    equations = [
        Equation(
            name=f"mu_trial_{phase.label}_{problem.components[component]}",
            unit="1",
            scale=1.0,
        )
        for component in admitted
    ]
    variables.append(Variable(name=f"tpd_{phase.label}", unit="1", scale=1.0))
    equations.append(Equation(name=f"sum_y_{phase.label}", unit="1", scale=1.0))
    return ClosureDeclaration(
        name=f"reactive_stability[{phase.label}]",
        variables=tuple(variables),
        equations=tuple(equations),
        declared_dof=0,
    )


def trial_from_seed(
    problem: ReactiveTpProblem,
    state: ReactiveTpState,
    phase: PhaseKind,
    seed: Sequence[float],
    options: SolverOptions | None = None,
) -> StabilityTrial:
    """Solve one trial phase from a seed composition."""
    if len(seed) != len(problem.components):
        raise ContractFailure(
            f"trial seed has {len(seed)} entries for {len(problem.components)} components"
        )
    admitted = [
        index
        for index, component in enumerate(problem.components)
        if problem.model.admits(phase, component)
    ]
    if not admitted:
        raise ContractFailure(f"the {phase.label} phase admits no component")
    fractions = [max(seed[component], 1.0e-30) for component in admitted]
    total = sum(fractions)
    fractions = [value / total for value in fractions]
    composition = [0.0] * len(problem.components)
    for position, component in enumerate(admitted):
        composition[component] = fractions[position]
    phase_state_value = problem.model.phase_state(
        phase,
        problem.components,
        problem.temperature,
        problem.pressure,
        composition,
    )
    tpd = 0.0
    for position, component in enumerate(admitted):
        mu = (
            problem.g0[component]
            + math.log(fractions[position])
            + phase_state_value.ln_phi[component]
        )
        projected = sum(
            problem.a_matrix[element][component] * state.element_potentials[element]
            for element in range(len(problem.element_names))
        )
        tpd += fractions[position] * (mu - projected)
    initial = [math.log(value) for value in fractions] + [tpd]
    declaration = _trial_declaration(problem, phase, admitted)
    system = _TrialSystem(problem, phase, admitted, state.element_potentials)
    try:
        solved = solve(
            declaration,
            system,
            initial,
            (),
            options if options is not None else SolverOptions(),
        )
    except Exception as error:
        raise ContractFailure(str(error), error) from error
    count = len(admitted)
    values = [math.exp(value) for value in solved.x[:count]]
    final_total = sum(values)
    final_composition = [0.0] * len(problem.components)
    for position, component in enumerate(admitted):
        final_composition[component] = values[position] / final_total
    final_state = problem.model.phase_state(
        phase,
        problem.components,
        problem.temperature,
        problem.pressure,
        final_composition,
    )
    return StabilityTrial(
        phase=phase,
        tpd=solved.x[count],
        composition=tuple(final_composition),
        state=final_state,
        certificate=solved.certificate,
        iterations=solved.iterations,
    )


def _default_seeds(
    problem: ReactiveTpProblem,
    state: ReactiveTpState,
    phase: PhaseKind,
    admitted: Sequence[int],
) -> list[list[float]]:
    seeds: list[list[float]] = []
    for row in state.phases:
        if row.kind is phase:
            seeds.append(list(row.composition))
            break
    feed_total = sum(problem.feed_moles)
    seeds.append([max(amount, 1.0e-30) / max(feed_total, 1.0e-30) for amount in problem.feed_moles])
    uniform = 1.0 / len(admitted)
    flat = [0.0] * len(problem.components)
    for component in admitted:
        flat[component] = uniform
    seeds.append(flat)
    for component in admitted:
        pure = [1.0e-12] * len(problem.components)
        pure[component] = 1.0
        total = sum(pure)
        seeds.append([value / total for value in pure])
    return seeds


def reactive_stability(
    problem: ReactiveTpProblem,
    state: ReactiveTpState,
    phase: PhaseKind,
    seeds: Sequence[Sequence[float]] | None = None,
    options: SolverOptions | None = None,
) -> StabilityReport:
    """Test one trial phase type from the supplied or generated seeds."""
    admitted = [
        index
        for index, component in enumerate(problem.components)
        if problem.model.admits(phase, component)
    ]
    candidates = (
        list(seeds) if seeds is not None else _default_seeds(problem, state, phase, admitted)
    )
    trials: list[StabilityTrial] = []
    failed = 0
    for seed in candidates:
        try:
            trials.append(trial_from_seed(problem, state, phase, seed, options))
        except (ContractFailure, InvalidInputError):
            failed += 1
    if not trials:
        raise ContractFailure(
            f"no seed produced a certified stationary trial for the {phase.label} phase"
        )
    trials.sort(key=lambda trial: trial.tpd)
    minimum = trials[0].tpd
    return StabilityReport(
        phase=phase,
        trials=tuple(trials),
        minimum_tpd=minimum,
        unstable=minimum < TPD_UNSTABLE_THRESHOLD,
        threshold=TPD_UNSTABLE_THRESHOLD,
        failed_seeds=failed,
    )


__all__ = [
    "TPD_UNSTABLE_THRESHOLD",
    "ContractFailure",
    "ElectrolyteModel",
    "ElectrolytePhaseState",
    "FurstElectrolyteModel",
    "IdealElectrolyteModel",
    "PhaseKind",
    "ReactivePhaseRow",
    "ReactiveTpProblem",
    "ReactiveTpState",
    "StabilityReport",
    "StabilityTrial",
    "query_phase_state",
    "reactive_stability",
    "trial_from_seed",
    "verify_reported_state",
]
