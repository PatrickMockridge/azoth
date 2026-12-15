"""``eos.amine_electrolyte_speciation`` - closed MDEA/CO2/water aqueous speciation.

Spec: ``specs/models/reactions/amine_electrolyte_speciation.toml``. Python twin of
``crates/azoth-reactions/src/amine_electrolyte_speciation.rs``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence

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


def _evaluate(
    mixture: object,
    reduced: object,
    references: list[float],
    components: Sequence[str],
    charges: list[float],
    a_matrix: list[list[float]],
    initial: list[float],
    active: list[tuple[_tables.ReactionRow, tuple[tuple[str, float], ...]]],
    temperature: float,
    moles: Sequence[float],
) -> tuple[list[float], list[float], float, float, float]:
    total = sum(moles)
    if total <= 0.0:
        raise InvalidInputError("moles", "the equilibrium composition has no positive total amount")
    x = [m / total for m in moles]
    kij = mixture.effective_kij(temperature)  # type: ignore[attr-defined]
    state = phase_state(reduced, kij, x, liquid=True)  # type: ignore[arg-type]
    ln_gamma = [
        ln_phi - reference for ln_phi, reference in zip(state.ln_phi, references, strict=True)
    ]

    net_charge = sum(charge * amount for charge, amount in zip(charges, moles, strict=True))
    charge_row = len(a_matrix) - 1
    max_element = 0.0
    for row in range(charge_row):
        now = sum(a * amount for a, amount in zip(a_matrix[row], moles, strict=True))
        before = sum(a * amount for a, amount in zip(a_matrix[row], initial, strict=True))
        max_element = max(max_element, abs(now - before))

    max_reaction = 0.0
    for reaction, species in active:
        k1, k2, k3, k4 = reaction.coefficients
        ln_k = k1 + k2 / temperature + k3 * math.log(temperature) + k4 * temperature
        ln_q = 0.0
        for name, coefficient in species:
            if name not in components:
                raise InvalidInputError(
                    "components",
                    f"the reaction `{reaction.name}` names {name}, which this fluid does not carry",
                )
            index = list(components).index(name)
            ln_q += coefficient * (math.log(max(x[index], MIN_MOLES)) + ln_gamma[index])
        max_reaction = max(max_reaction, abs(ln_q - ln_k))
    return x, ln_gamma, net_charge, max_element, max_reaction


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

    names = list(components)
    entries = [entry(name) for name in names]
    fluid, _ = electrolyte_cpa_statoil_mixture_of(names)
    reduced = reduced_parameters(fluid, t_si, p_si)
    warnings.extend(reduced.warnings)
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
    a_matrix = _element_matrix(names)
    active = _active_reactions(names)

    current = list(initial)
    iterations = 0
    diagnostics: tuple[list[float], list[float], float, float, float] | None = None
    last_warnings: tuple[Warning, ...] = ()
    for outer in range(MAX_OUTER_ITERATIONS):
        iterations = outer + 1
        total = sum(current)
        x = [m / total for m in current]
        state = phase_state(reduced, fluid.effective_kij(t_si), x, liquid=True)
        ln_gamma = [
            ln_phi - reference for ln_phi, reference in zip(state.ln_phi, references, strict=True)
        ]
        phase_charge = sum(charge * amount for charge, amount in zip(charges, current, strict=True))
        solved = reactive_phase_equilibrium(
            names,
            "standard",
            "aqueous",
            [from_si(m, "mol") for m in current],
            from_si(phase_charge, "mol"),
            from_si(total, "mol"),
            True,
            ln_gamma,
            from_si(t_si, "K"),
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
        evaluated = _evaluate(
            fluid,
            reduced,
            references,
            names,
            charges,
            a_matrix,
            initial,
            active,
            t_si,
            current,
        )
        x_final, ln_gamma_final, net_charge, max_element, max_reaction = evaluated
        diagnostics = evaluated
        certified = (
            max_reaction <= REACTION_LOG_RESIDUAL_TOLERANCE
            and abs(net_charge) <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
            and max_element <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES
        )
        if certified:
            break
        if outer + 1 == MAX_OUTER_ITERATIONS:
            raise PropertyUnavailableError(
                "amine electrolyte",
                "a converged chemical equilibrium",
                f"no certification within {MAX_OUTER_ITERATIONS} outer passes; the "
                f"remaining reaction residual is {max_reaction}",
            )
    if diagnostics is None:
        raise PropertyUnavailableError(
            "amine electrolyte", "a converged chemical equilibrium", "the solve produced no state"
        )
    x_final, ln_gamma_final, net_charge, max_element, max_reaction = diagnostics
    certified = (
        max_reaction <= REACTION_LOG_RESIDUAL_TOLERANCE
        and abs(net_charge) <= REACTIVE_PHASE_CHARGE_TOLERANCE_MOLES
        and max_element <= ELEMENT_BALANCE_RESIDUAL_TOLERANCE_MOLES
    )
    if not certified:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a converged chemical equilibrium",
            f"reaction residual {max_reaction}, charge {net_charge} mol, "
            f"element residual {max_element} mol",
        )

    h3o = names.index("H3O+")
    activity = x_final[h3o] * math.exp(ln_gamma_final[h3o])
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

    warnings.extend(last_warnings)
    return AmineElectrolyteSpeciationResult(
        amounts=tuple(from_si(value, "mol") for value in current),
        mole_fractions=tuple(x_final),
        activity_coefficients=tuple(math.exp(value) for value in ln_gamma_final),
        ph=ph,
        net_charge_moles=from_si(net_charge, "mol"),
        max_element_residual=from_si(max_element, "mol"),
        max_reaction_log_residual=max_reaction,
        iterations=iterations,
        warnings=tuple(warnings),
    )


__all__ = ["amine_electrolyte_speciation"]
