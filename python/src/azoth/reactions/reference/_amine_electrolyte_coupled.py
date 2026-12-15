"""Shared coupled phase/chemistry operations for the amine electrolyte models.

Python twin of ``crates/azoth-reactions/src/amine_electrolyte_coupled.rs``.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Any

from azoth.core.errors import (
    InvalidInputError,
    PropertyUnavailableError,
    SolverNotConvergedError,
)
from azoth.core.units import quantity
from azoth.eos.reference.molar_enthalpy_entropy import molar_enthalpy_entropy
from azoth.reactions.reference.amine_electrolyte_speciation import _Context

MAX_COUPLED_ITERATIONS = 200
INNER_PHASE_ITERATIONS = 100
INNER_PHASE_TOLERANCE = 1.0e-12
PHASE_FRACTION_FLOOR = 1.0e-12
K_FLOOR = 1.0e-50
K_CEILING = 1.0e50

REACTION_LOG_RESIDUAL_TOLERANCE = 2.0e-6
CHARGE_TOLERANCE_MOLES = 1.0e-10
ELEMENT_BALANCE_TOLERANCE_MOLES = 1.0e-8
PHASE_LOG_FUGACITY_TOLERANCE = 1.0e-8

EXTRAPOLATION_PERIOD = 4
MAX_EXTRAPOLATION_FACTOR = 12.0

SCREEN_MAX_STEPS = 300
SCREEN_FLOOR = 1.0e-50
SCREEN_CHANGE_TOLERANCE = 1.0e-10
SCREEN_DISTANCE_TOLERANCE = 1.0e-8
SCREEN_DISTANCE_CHANGE_TOLERANCE = 1.0e-11
SCREEN_AMBIGUITY_TOLERANCE = 1.0e-6
SCREEN_EARLY_CHANGE = 1.0e-6
SCREEN_EARLY_DISTANCE = 1.0e-4
SCREEN_PHASE_MATCH_TOLERANCE = 1.0e-5
GAS_ION_TOLERANCE = 1.0e-40


@dataclass(frozen=True, slots=True)
class PhaseSplit:
    beta_gas: float
    x_gas: list[float]
    x_aqueous: list[float]
    ln_phi_gas: list[float]
    ln_phi_aqueous: list[float]


@dataclass(frozen=True, slots=True)
class TrialPoint:
    distance: float
    composition: list[float]


@dataclass(frozen=True, slots=True)
class ScreenReport:
    unstable: bool
    minimum_distance: float
    trial_composition: list[float] | None


def ion_mask(context: _Context) -> list[bool]:
    return [charge != 0.0 for charge in context.charges]


def water_index(context: _Context) -> int:
    try:
        return context.components.index("water")
    except ValueError as exc:
        raise InvalidInputError(
            "components", "the supported electrochemistry has no water component"
        ) from exc


def solute_seeds(
    context: _Context,
    composition: Sequence[float],
    ions: Sequence[bool],
    water: int,
) -> list[int]:
    return [
        index
        for index in range(len(context.components))
        if index != water and not ions[index] and composition[index] > SCREEN_FLOOR
    ]


def ionic_rachford_rice(z: Sequence[float], k: Sequence[float], beta: float) -> float:
    return sum(
        overall * (ratio - 1.0) / (1.0 + beta * (ratio - 1.0))
        for overall, ratio in zip(z, k, strict=True)
    )


def solve_ionic_beta(z: Sequence[float], k: Sequence[float]) -> float | None:
    low = PHASE_FRACTION_FLOOR
    high = 1.0 - PHASE_FRACTION_FLOOR
    r_low = ionic_rachford_rice(z, k, low)
    r_high = ionic_rachford_rice(z, k, high)
    if not (math.isfinite(r_low) and math.isfinite(r_high)) or r_low <= 0.0 or r_high >= 0.0:
        return None
    for _ in range(INNER_PHASE_ITERATIONS):
        middle = 0.5 * (low + high)
        residual = ionic_rachford_rice(z, k, middle)
        if residual > 0.0:
            low = middle
        else:
            high = middle
    return 0.5 * (low + high)


def project_phase_split(
    context: _Context,
    overall_z: Sequence[float],
    x_gas_seed: Sequence[float],
    x_aqueous_seed: Sequence[float],
) -> PhaseSplit | None:
    n = len(overall_z)
    ions = ion_mask(context)
    x_gas = list(x_gas_seed)
    x_aqueous = list(x_aqueous_seed)
    for _ in range(1, INNER_PHASE_ITERATIONS + 1):
        gas_state = context.phase_state(x_gas, liquid=False)
        aqueous_state = context.phase_state(x_aqueous, liquid=True)
        k = [0.0] * n
        for index in range(n):
            if ions[index]:
                k[index] = 0.0
            else:
                ratio = math.exp(aqueous_state.ln_phi[index] - gas_state.ln_phi[index])
                if not math.isfinite(ratio) or ratio <= 0.0:
                    return None
                k[index] = max(K_FLOOR, min(K_CEILING, ratio))
        beta_gas = solve_ionic_beta(overall_z, k)
        if beta_gas is None:
            return None
        next_gas = [0.0] * n
        next_aqueous = [0.0] * n
        max_change = 0.0
        for index in range(n):
            denominator = 1.0 + beta_gas * (k[index] - 1.0)
            if not (denominator > 0.0) or not math.isfinite(denominator):
                return None
            aqueous = overall_z[index] / denominator
            gas = k[index] * aqueous
            max_change = max(
                max_change,
                abs(aqueous - x_aqueous[index]),
                abs(gas - x_gas[index]),
            )
            next_aqueous[index] = aqueous
            next_gas[index] = gas
        x_gas = next_gas
        x_aqueous = next_aqueous
        if max_change < INNER_PHASE_TOLERANCE:
            return PhaseSplit(
                beta_gas=beta_gas,
                x_gas=x_gas,
                x_aqueous=x_aqueous,
                ln_phi_gas=list(gas_state.ln_phi),
                ln_phi_aqueous=list(aqueous_state.ln_phi),
            )
    raise SolverNotConvergedError(
        INNER_PHASE_ITERATIONS, INNER_PHASE_TOLERANCE, INNER_PHASE_TOLERANCE
    )


def normalised_trial(
    context: _Context,
    reference_x: Sequence[float],
    reference_ln_phi: Sequence[float],
    ions: Sequence[bool],
    *,
    liquid: bool,
    seed_index: int,
    water: int,
) -> TrialPoint:
    n = len(reference_x)
    x = [
        SCREEN_FLOOR
        if ions[index]
        else (0.9999 if index == seed_index else (0.0001 if index == water else SCREEN_FLOOR))
        for index in range(n)
    ]
    change = 0.0
    previous_distance = math.nan
    for _ in range(1, SCREEN_MAX_STEPS + 1):
        trial = context.phase_state(x, liquid=liquid)
        weights = [0.0] * n
        total = 0.0
        for index in range(n):
            if ions[index] or reference_x[index] <= SCREEN_FLOOR:
                continue
            weight = reference_x[index] * math.exp(reference_ln_phi[index] - trial.ln_phi[index])
            if not (weight > 0.0) or not math.isfinite(weight):
                raise PropertyUnavailableError(
                    "amine electrolyte",
                    "a tangent-plane screen",
                    f"the trial weight {weight} at component {index} is not positive",
                )
            weights[index] = weight
            total += weight
        if not (total > 0.0) or not math.isfinite(total):
            raise PropertyUnavailableError(
                "amine electrolyte",
                "a tangent-plane screen",
                f"the trial weight sum {total} is not positive",
            )
        change = 0.0
        for index in range(n):
            updated = max(weights[index] / total, SCREEN_FLOOR)
            change = max(change, abs(updated - x[index]))
            x[index] = updated
        distance = -math.log(total)
        distance_change = (
            abs(distance - previous_distance) if math.isfinite(previous_distance) else math.inf
        )
        previous_distance = distance
        if (
            change < SCREEN_CHANGE_TOLERANCE
            or (change < SCREEN_EARLY_CHANGE and abs(distance) > SCREEN_EARLY_DISTANCE)
            or (
                distance_change < SCREEN_DISTANCE_CHANGE_TOLERANCE
                and abs(distance) > SCREEN_EARLY_DISTANCE
            )
        ):
            return TrialPoint(distance=distance, composition=x)
    raise SolverNotConvergedError(SCREEN_MAX_STEPS, change, SCREEN_CHANGE_TOLERANCE)


def screen_root(
    context: _Context,
    reference_x: Sequence[float],
    reference_ln_phi: Sequence[float],
    *,
    liquid: bool,
    excluded: Sequence[float] | None,
) -> ScreenReport:
    ions = ion_mask(context)
    water = water_index(context)
    seeds = solute_seeds(context, reference_x, ions, water)
    if not seeds:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a tangent-plane screen",
            "the phase has no molecular solute to seed a trial",
        )
    distances: list[float] = []
    trial_composition: list[float] | None = None
    minimum = math.inf
    for seed in seeds:
        point = normalised_trial(
            context,
            reference_x,
            reference_ln_phi,
            ions,
            liquid=liquid,
            seed_index=seed,
            water=water,
        )
        if excluded is not None:
            matches = all(
                abs(trial - known) <= SCREEN_PHASE_MATCH_TOLERANCE
                for trial, known in zip(point.composition, excluded, strict=True)
            )
            if matches:
                continue
        distances.append(point.distance)
        if point.distance < minimum:
            minimum = point.distance
            trial_composition = point.composition
    if not distances:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            "no trial is distinct from the known coexisting phase",
        )
    spread = max(distances) - minimum
    if spread > SCREEN_AMBIGUITY_TOLERANCE:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            f"the screen's seeds disagree by {spread} in tangent-plane distance",
        )
    if abs(minimum) <= SCREEN_DISTANCE_TOLERANCE:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "an unambiguous tangent-plane screen",
            f"the tangent-plane distance {minimum} is inside the screen tolerance",
        )
    return ScreenReport(
        unstable=minimum < -SCREEN_DISTANCE_TOLERANCE,
        minimum_distance=minimum,
        trial_composition=trial_composition,
    )


def screen_second_liquid(
    context: _Context,
    x_liquid: Sequence[float],
    ln_phi_liquid: Sequence[float],
    known_phase: Sequence[float] | None = None,
) -> None:
    report = screen_root(
        context,
        x_liquid,
        ln_phi_liquid,
        liquid=True,
        excluded=known_phase,
    )
    if report.unstable:
        raise PropertyUnavailableError(
            "amine electrolyte",
            "a single liquid phase",
            f"a liquid-root tangent-plane trial is unstable at distance {report.minimum_distance}",
        )


def screen_vapor(
    context: _Context,
    x_liquid: Sequence[float],
    ln_phi_liquid: Sequence[float],
) -> ScreenReport:
    return screen_root(
        context,
        x_liquid,
        ln_phi_liquid,
        liquid=False,
        excluded=None,
    )


def phase_log_fugacity_residual(
    x_gas: Sequence[float],
    ln_phi_gas: Sequence[float],
    x_aqueous: Sequence[float],
    ln_phi_aqueous: Sequence[float],
    ions: Sequence[bool],
) -> float:
    worst = 0.0
    for index in range(len(x_gas)):
        if ions[index] or x_gas[index] <= 1.0e-30 or x_aqueous[index] <= 1.0e-30:
            continue
        ratio = (x_gas[index] * math.exp(ln_phi_gas[index])) / (
            x_aqueous[index] * math.exp(ln_phi_aqueous[index])
        )
        if ratio > 0.0 and math.isfinite(ratio):
            worst = max(worst, abs(math.log(ratio)))
    return worst


def element_residual(
    context: _Context,
    moles: Sequence[float],
    feed: Sequence[float],
) -> float:
    matrix = context.a_matrix
    charge_row = len(matrix) - 1
    worst = 0.0
    for row in range(charge_row):
        now = sum(
            coefficient * amount for coefficient, amount in zip(matrix[row], moles, strict=True)
        )
        before = sum(
            coefficient * amount for coefficient, amount in zip(matrix[row], feed, strict=True)
        )
        worst = max(worst, abs(now - before))
    return worst


def charge_moles(context: _Context, moles: Sequence[float]) -> float:
    return sum(charge * amount for charge, amount in zip(context.charges, moles, strict=True))


def mixture_molar_enthalpy(
    context: _Context,
    phases: Sequence[tuple[float, Sequence[float], Any]],
) -> float:
    total_moles = 0.0
    total_enthalpy = 0.0
    for moles, composition, state in phases:
        molar = molar_enthalpy_entropy(
            context.fluid,
            context.ideal_gas,
            quantity(context.temperature, "K"),
            quantity(context.pressure, "Pa"),
            list(composition),
            float(state.z),
        )
        total_moles += moles
        total_enthalpy += moles * float(molar.h.to("J/mol").magnitude)
    if total_moles <= 0.0:
        raise InvalidInputError("phase_moles", "the phases carry no positive total moles")
    return total_enthalpy / total_moles


def component_index(context: _Context, name: str) -> int:
    try:
        return context.components.index(name)
    except ValueError as exc:
        raise InvalidInputError("components", f"the slate does not carry `{name}`") from exc


def extrapolation_factor(previous: Sequence[float], delta: Sequence[float]) -> float:
    dot = 0.0
    norm = 0.0
    for current, prior in zip(delta, previous, strict=True):
        dot += current * prior
        norm += prior * prior
    if dot > 0.0 and dot < norm and norm > 0.0:
        return min(norm / (norm - dot), MAX_EXTRAPOLATION_FACTOR)
    return 1.0


def normalise_amounts(moles: Sequence[float]) -> list[float]:
    total = sum(moles)
    return [value / total for value in moles]


__all__ = [
    "CHARGE_TOLERANCE_MOLES",
    "ELEMENT_BALANCE_TOLERANCE_MOLES",
    "EXTRAPOLATION_PERIOD",
    "GAS_ION_TOLERANCE",
    "MAX_COUPLED_ITERATIONS",
    "MAX_EXTRAPOLATION_FACTOR",
    "PHASE_LOG_FUGACITY_TOLERANCE",
    "REACTION_LOG_RESIDUAL_TOLERANCE",
    "PhaseSplit",
    "ScreenReport",
    "TrialPoint",
    "charge_moles",
    "component_index",
    "element_residual",
    "extrapolation_factor",
    "ion_mask",
    "mixture_molar_enthalpy",
    "normalise_amounts",
    "phase_log_fugacity_residual",
    "project_phase_split",
    "screen_second_liquid",
    "screen_vapor",
]
