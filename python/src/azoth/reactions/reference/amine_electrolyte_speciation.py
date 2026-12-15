"""``reactions.amine_electrolyte_speciation`` - closed MDEA/CO2/water aqueous speciation.

Spec: ``specs/models/reactions/amine_electrolyte_speciation.toml``. Python twin of
``crates/azoth-reactions/src/amine_electrolyte_speciation.rs``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, PropertyUnavailableError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineElectrolyteSpeciationResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import SOLVENT, electrolyte_cpa_statoil_mixture_of, entry
from azoth.eos.reference._electrolyte_activity import (
    infinite_dilute_log_fugacity,
    pure_log_fugacity,
)
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.reactions.reference import _tables
from azoth.reactions.reference.chemical_equilibrium import MIN_MOLES
from azoth.reactions.reference.reactive_phase_equilibrium import (
    ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES,
    REACTION_LOG_RESIDUAL_TOLERANCE,
    REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES,
    _element_matrix,
    reactive_phase_equilibrium,
)
from azoth.reactions.reference.reference_potentials import side_is_present

MODEL_ID = "reactions.amine_electrolyte_speciation"

SUPPORTED_COMPONENTS = [
    "CO2",
    "water",
    "MDEA",
    "MDEA+",
    "H3O+",
    "OH-",
    "HCO3-",
    "CO3--",
]
MAX_OUTER_ITERATIONS = 100
CHEMICAL_TOLERANCE = 1.0e-8


def _spec() -> dict[str, object]:
    return _models_gen.model(MODEL_ID)


def _si(spec: dict[str, object], name: str, value: float | Q) -> float:
    if isinstance(value, int | float):
        return float(value)
    return input_to_si(spec, name, value)


def _validate_slate(components: Sequence[str]) -> None:
    seen = sorted(components)
    wanted = sorted(SUPPORTED_COMPONENTS)
    if seen != wanted:
        raise InvalidInputError(
            "components",
            f"only the closed MDEA/CO2/water slate is supported: "
            f"{', '.join(SUPPORTED_COMPONENTS)}. The supplied slate is "
            f"{', '.join(components) if components else '<empty>'}",
        )


def _active_reactions(
    components: Sequence[str],
) -> list[tuple[_tables.ReactionRow, tuple[tuple[str, float], ...]]]:
    present = {name: i for i, name in enumerate(components)}
    out: list[tuple[_tables.ReactionRow, tuple[tuple[str, float], ...]]] = []
    for row in _tables.reactions("standard"):
        if not row.use_reaction:
            continue
        species = _tables.stoichiometry(row.name)
        if not species:
            continue
        if not side_is_present(species, present, negative=True) and not side_is_present(
            species, present, negative=False
        ):
            continue
        out.append((row, species))
    return out


@dataclass(frozen=True, slots=True)
class _Diagnostics:
    x: list[float]
    ln_gamma: list[float]
    net_charge_moles: float
    max_element_residual: float
    max_reaction_log_residual: float


class _Context:
    """The fixed-slate electrolyte phase context at one ``(T, P)``.

    Shared with the coupled flash and bubble models so the mixture, reduced state,
    reference fugacities, charges, element matrix and active reactions are built once.
    """

    def __init__(self, components: Sequence[str], t_si: float, p_si: float) -> None:
        _validate_slate(components)
        names = list(components)
        entries = [entry(name) for name in names]
        fluid, ideal_gas = electrolyte_cpa_statoil_mixture_of(names)
        reduced = reduced_parameters(fluid, t_si, p_si)
        references = [
            pure_log_fugacity(name, t_si, p_si)
            if component_entry.reference_state == SOLVENT
            else infinite_dilute_log_fugacity(name, "water", t_si, p_si)
            for name, component_entry in zip(names, entries, strict=True)
        ]
        charges: list[float] = []
        for name in names:
            charge = _tables.ionic_charge(name)
            if charge is None:
                raise InvalidInputError(
                    "components",
                    f"`{name}` has no ionic-charge row in the component databank",
                )
            charges.append(charge)
        self.components = names
        self.entries = entries
        self.fluid = fluid
        self.ideal_gas = ideal_gas
        self.reduced = reduced
        self.kij = fluid.effective_kij(t_si)
        self.references = references
        self.charges = charges
        self.a_matrix = _element_matrix(names)
        self.active = _active_reactions(names)
        self.temperature = t_si
        self.pressure = p_si
        self.preflight_warnings: list[Warning] = list(reduced.warnings)

    def ln_gamma(self, ln_phi: Sequence[float]) -> list[float]:
        return [
            ln_phi - reference for ln_phi, reference in zip(ln_phi, self.references, strict=True)
        ]

    def phase_state(self, x: Sequence[float], *, liquid: bool) -> Any:
        return phase_state(self.reduced, self.kij, list(x), liquid=liquid)

    def evaluate(self, moles: Sequence[float], initial: Sequence[float]) -> _Diagnostics:
        total = sum(moles)
        if total <= 0.0:
            raise InvalidInputError(
                "moles", "the equilibrium composition has no positive total amount"
            )
        x = [m / total for m in moles]
        state = phase_state(self.reduced, self.kij, x, liquid=True)
        ln_gamma = self.ln_gamma(state.ln_phi)
        return self.evaluate_with_ln_gamma(moles, initial, x, ln_gamma)

    def evaluate_with_ln_gamma(
        self,
        moles: Sequence[float],
        initial: Sequence[float],
        x: Sequence[float],
        ln_gamma: Sequence[float],
    ) -> _Diagnostics:
        net_charge = sum(
            charge * amount for charge, amount in zip(self.charges, moles, strict=True)
        )
        charge_row = len(self.a_matrix) - 1
        max_element = 0.0
        for row in range(charge_row):
            now = sum(a * amount for a, amount in zip(self.a_matrix[row], moles, strict=True))
            before = sum(a * amount for a, amount in zip(self.a_matrix[row], initial, strict=True))
            max_element = max(max_element, abs(now - before))

        max_reaction = 0.0
        for reaction, species in self.active:
            k1, k2, k3, k4 = reaction.coefficients
            ln_k = (
                k1 + k2 / self.temperature + k3 * math.log(self.temperature) + k4 * self.temperature
            )
            ln_q = 0.0
            for name, coefficient in species:
                if name not in self.components:
                    raise InvalidInputError(
                        "components",
                        f"the reaction `{reaction.name}` names {name}, "
                        "which this fluid does not carry",
                    )
                index = self.components.index(name)
                ln_q += coefficient * (math.log(max(x[index], MIN_MOLES)) + ln_gamma[index])
            max_reaction = max(max_reaction, abs(ln_q - ln_k))
        return _Diagnostics(
            x=list(x),
            ln_gamma=list(ln_gamma),
            net_charge_moles=net_charge,
            max_element_residual=max_element,
            max_reaction_log_residual=max_reaction,
        )

    def reaction_step(self, current: Sequence[float], ln_gamma: Sequence[float]) -> list[float]:
        phase_charge = sum(
            charge * amount for charge, amount in zip(self.charges, current, strict=True)
        )
        total = sum(current)
        solved = reactive_phase_equilibrium(
            self.components,
            "standard",
            "aqueous",
            [from_si(m, "mol") for m in current],
            from_si(phase_charge, "mol"),
            from_si(total, "mol"),
            True,
            list(ln_gamma),
            from_si(self.temperature, "K"),
            float(MAX_OUTER_ITERATIONS),
            CHEMICAL_TOLERANCE,
            concentration_basis="mole_fraction",
            seed="none",
        )
        if solved.skipped:
            raise PropertyUnavailableError(
                "amine electrolyte",
                "a reactive aqueous phase",
                "the phase operation skipped the solve",
            )
        return [float(value.to("mol").magnitude) for value in solved.moles]

    def solve_certified(
        self, initial: Sequence[float]
    ) -> tuple[list[float], _Diagnostics, int, tuple[Warning, ...]]:
        return self.solve_certified_from(initial, initial)

    def solve_certified_from(
        self, initial: Sequence[float], start: Sequence[float]
    ) -> tuple[list[float], _Diagnostics, int, tuple[Warning, ...]]:
        current = list(start)
        iterations = 0
        diagnostics: _Diagnostics | None = None
        last_warnings: tuple[Warning, ...] = ()
        for outer in range(MAX_OUTER_ITERATIONS):
            iterations = outer + 1
            total = sum(current)
            x = [m / total for m in current]
            state = phase_state(self.reduced, self.kij, x, liquid=True)
            ln_gamma = self.ln_gamma(state.ln_phi)
            phase_charge = sum(
                charge * amount for charge, amount in zip(self.charges, current, strict=True)
            )
            solved = reactive_phase_equilibrium(
                self.components,
                "standard",
                "aqueous",
                [from_si(m, "mol") for m in current],
                from_si(phase_charge, "mol"),
                from_si(total, "mol"),
                True,
                ln_gamma,
                from_si(self.temperature, "K"),
                float(MAX_OUTER_ITERATIONS),
                CHEMICAL_TOLERANCE,
                concentration_basis="mole_fraction",
                seed="none",
            )
            if solved.skipped:
                raise PropertyUnavailableError(
                    "amine electrolyte",
                    "a reactive aqueous phase",
                    "the phase operation skipped the solve",
                )
            current = [float(value.to("mol").magnitude) for value in solved.moles]
            last_warnings = solved.warnings
            diagnostics = self.evaluate(current, initial)
            certified = (
                diagnostics.max_reaction_log_residual <= REACTION_LOG_RESIDUAL_TOLERANCE
                and abs(diagnostics.net_charge_moles) <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
                and diagnostics.max_element_residual <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES
            )
            if certified:
                break
            if outer + 1 == MAX_OUTER_ITERATIONS:
                raise PropertyUnavailableError(
                    "amine electrolyte",
                    "a converged chemical equilibrium",
                    f"no certification within {MAX_OUTER_ITERATIONS} outer passes; the "
                    f"remaining reaction residual is {diagnostics.max_reaction_log_residual}",
                )
        if diagnostics is None:
            raise PropertyUnavailableError(
                "amine electrolyte",
                "a converged chemical equilibrium",
                "the solve produced no state",
            )
        certified = (
            diagnostics.max_reaction_log_residual <= REACTION_LOG_RESIDUAL_TOLERANCE
            and abs(diagnostics.net_charge_moles) <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
            and diagnostics.max_element_residual <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES
        )
        if not certified:
            raise PropertyUnavailableError(
                "amine electrolyte",
                "a converged chemical equilibrium",
                f"reaction residual {diagnostics.max_reaction_log_residual}, charge "
                f"{diagnostics.net_charge_moles} mol, element residual "
                f"{diagnostics.max_element_residual} mol",
            )
        return current, diagnostics, iterations, last_warnings

    def activity_ph(self, x: Sequence[float], ln_gamma: Sequence[float]) -> float:
        h3o = self.components.index("H3O+")
        activity = x[h3o] * math.exp(ln_gamma[h3o])
        if not (activity > 1.0e-20) or not math.isfinite(activity):
            raise PropertyUnavailableError(
                "H3O+",
                "an activity-based pH",
                f"the H3O+ activity is {activity}, below the class's 1e-20 branch",
            )
        ph = -math.log10(activity)
        if not -2.0 <= ph <= 16.0:
            raise PropertyUnavailableError(
                "H3O+",
                "an activity-based pH",
                f"pH {ph} is outside the class's -2 to 16 band",
            )
        return ph


def amine_electrolyte_speciation(
    components: Sequence[str],
    moles: Sequence[Q],
    T: Q,
    P: Q,
) -> AmineElectrolyteSpeciationResult:
    """Closed MDEA/CO2/water aqueous speciation.

    Args:
        components: the eight supported species, in any order.
        moles: the positive starting amount of each species.
        T: absolute temperature.
        P: absolute pressure.

    Returns:
        The certified species amounts and mole fractions, activity coefficients, pH,
        charge and element residuals, the largest reaction log residual and the outer
        passes taken.

    Raises:
        InvalidInputError: for another slate, a length mismatch, or a non-positive or
            non-finite amount.
        PropertyUnavailableError: when certification is not reached or the H3O+ activity
            leaves the activity-pH branch.
        OutOfRangeError: for a non-positive temperature or pressure.
    """
    spec = _spec()
    checks = checks_for(spec)
    warnings: list[Warning] = []

    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t_si, "P": p_si}.get, warnings)

    _validate_slate(components)
    if len(moles) != len(components):
        raise InvalidInputError(
            "moles", f"{len(components)} component(s) and {len(moles)} mole amount(s)"
        )
    initial = [_si(spec, "moles", value) for value in moles]
    for index, amount in enumerate(initial):
        if not math.isfinite(amount) or amount <= 0.0:
            raise InvalidInputError(
                "moles",
                f"amount {index} ({components[index]}) is {amount}; every species starts "
                f"positive and finite",
            )

    context = _Context(components, t_si, p_si)
    warnings.extend(context.preflight_warnings)
    current, diagnostics, iterations, last_warnings = context.solve_certified(initial)
    ph = context.activity_ph(diagnostics.x, diagnostics.ln_gamma)
    warnings.extend(last_warnings)
    return AmineElectrolyteSpeciationResult(
        amounts=tuple(from_si(value, "mol") for value in current),
        mole_fractions=tuple(diagnostics.x),
        activity_coefficients=tuple(math.exp(value) for value in diagnostics.ln_gamma),
        ph=ph,
        net_charge_moles=from_si(diagnostics.net_charge_moles, "mol"),
        max_element_residual=from_si(diagnostics.max_element_residual, "mol"),
        max_reaction_log_residual=diagnostics.max_reaction_log_residual,
        iterations=iterations,
        warnings=tuple(warnings),
    )


__all__ = ["amine_electrolyte_speciation"]
