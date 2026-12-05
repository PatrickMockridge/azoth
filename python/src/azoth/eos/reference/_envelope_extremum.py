"""The shared ``EnvelopeExtremum`` arithmetic for the two criconden refinements.

The rust kernel carries the derivation and the pinned members; this is the same
arithmetic. Both references call :func:`refine` and only differ in whether ``ln T`` or
``ln P`` is the independent coordinate.
"""

from __future__ import annotations

import math
from typing import NamedTuple

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import PhaseState, phase_state, reduced_parameters
from azoth.eos.reference.pt_phase_envelope import (
    _compositions,
    _norm2,
    _normalised,
    _point,
    _solve_linear,
)

SEARCH_MAX = 20
CORRECTOR_MAX = 20
CURVATURE_INCREMENT = 1.0e-4
STATIONARY = 1.0e-8
STEP_CLAMP = 0.08
CORRECTOR_TOLERANCE = 1.0e-10
STEP_SCALE = 0.5
SPLIT_TOLERANCE = 1.0e-7
SLOT_Z = 1.0e-12
BETA_EPSILON = 1.0e-8


class Refined(NamedTuple):
    """The converged refinement, before the caller's units and result type."""

    temperature: float
    pressure: float
    liquid_composition: tuple[float, ...]
    vapour_composition: tuple[float, ...]
    k: tuple[float, ...]
    vapour_fraction: float


def _states(
    mixture: Mixture,
    t: float,
    p: float,
    z: list[float],
    k: list[float],
    beta: float,
    *,
    gas_first: bool,
) -> tuple[PhaseState, PhaseState]:
    """The two phase states for one root assignment, at the K-derived compositions."""
    x_raw, y_raw = _compositions(z, k, beta)
    x = _normalised(x_raw)
    y = _normalised(y_raw)
    reduced = reduced_parameters(mixture, t, p)
    kij = mixture.effective_kij(reduced.t_kelvin)
    if gas_first:
        return (
            phase_state(reduced, kij, y, liquid=False),
            phase_state(reduced, kij, x, liquid=True),
        )
    return (
        phase_state(reduced, kij, y, liquid=True),
        phase_state(reduced, kij, x, liquid=False),
    )


def _seed_error(
    mixture: Mixture,
    t: float,
    p: float,
    z: list[float],
    k: list[float],
    beta: float,
    *,
    gas_first: bool,
) -> float:
    first, second = _states(mixture, t, p, z, k, beta, gas_first=gas_first)
    error = 0.0
    for i, zi in enumerate(z):
        if zi > 0.0:
            residual = math.log(k[i]) + first.ln_phi[i] - second.ln_phi[i]
            error += residual * residual
    return error


class _Corrector:
    def __init__(
        self,
        mixture: Mixture,
        z: list[float],
        beta: float,
        u: list[float],
        independent: int,
        dependent: int,
    ) -> None:
        self.mixture = mixture
        self.z = z
        self.beta = beta
        self.u = u
        self.independent = independent
        self.dependent = dependent
        self.tangent: list[float] | None = None

    def solve(self) -> None:
        coordinate = self.u[self.independent]
        previous_coordinate = math.nan
        previous_slope = math.nan
        stationary_solution: list[float] | None = None
        last_slope = math.nan
        for _ in range(SEARCH_MAX):
            slope = self.slope_at(coordinate)
            last_slope = slope
            stationary = abs(slope) < STATIONARY
            with_coordinate = coordinate - previous_coordinate
            curvature = (
                (slope - previous_slope) / with_coordinate if with_coordinate != 0.0 else math.nan
            )
            if stationary or curvature >= 0.0 or not math.isfinite(curvature):
                if stationary:
                    stationary_solution = list(self.u)
                forward = self.slope_at(coordinate + CURVATURE_INCREMENT)
                fresh = (forward - slope) / CURVATURE_INCREMENT
                if fresh >= 0.0 or not math.isfinite(fresh):
                    raise SolverNotConvergedError(SEARCH_MAX, slope, STATIONARY)
                if stationary:
                    if stationary_solution is not None:
                        self.u = stationary_solution
                    return
                step = -slope / fresh
                if not math.isfinite(step):
                    raise SolverNotConvergedError(SEARCH_MAX, slope, STATIONARY)
                coordinate += max(-STEP_CLAMP, min(STEP_CLAMP, step))
                continue
            previous_coordinate = coordinate
            previous_slope = slope
            step = -slope / curvature
            if not math.isfinite(step):
                raise SolverNotConvergedError(SEARCH_MAX, slope, STATIONARY)
            coordinate += max(-STEP_CLAMP, min(STEP_CLAMP, step))
        raise SolverNotConvergedError(SEARCH_MAX, last_slope, STATIONARY)

    def slope_at(self, coordinate: float) -> float:
        n = len(self.z)
        if not math.isfinite(coordinate):
            raise SolverNotConvergedError(0, math.nan, CORRECTOR_TOLERANCE)
        if self.tangent is not None:
            delta = coordinate - self.u[self.independent]
            if math.isfinite(delta):
                self.u = [
                    value + delta * tangent
                    for value, tangent in zip(self.u, self.tangent, strict=True)
                ]
        self.u[self.independent] = coordinate
        last = (self.independent, coordinate)
        last_residual = math.nan
        for iteration in range(CORRECTOR_MAX):
            f, jac = _point(
                self.mixture,
                self.u,
                self.beta,
                self.z,
                last,
                want_jacobian=True,
                form="upstream_raw",
            )
            residual = _norm2(f)
            last_residual = residual
            if residual < CORRECTOR_TOLERANCE:
                k = [math.exp(value) for value in self.u[:n]]
                x_raw, y_raw = _compositions(self.z, k, self.beta)
                x = _normalised(x_raw)
                y = _normalised(y_raw)
                split = sum(abs(a - b) for a, b in zip(x, y, strict=True))
                if split <= SPLIT_TOLERANCE:
                    raise SolverNotConvergedError(iteration + 1, residual, CORRECTOR_TOLERANCE)
                if jac is None:
                    raise SolverNotConvergedError(iteration + 1, residual, CORRECTOR_TOLERANCE)
                rhs = [0.0] * (n + 2)
                rhs[n + 1] = 1.0
                tangent = _solve_linear(jac, rhs)
                if tangent is None or any(not math.isfinite(value) for value in tangent):
                    raise SolverNotConvergedError(iteration + 1, residual, CORRECTOR_TOLERANCE)
                self.tangent = tangent
                return tangent[self.dependent]
            if jac is None:
                raise SolverNotConvergedError(iteration + 1, residual, CORRECTOR_TOLERANCE)
            step = _solve_linear(jac, list(f))
            if step is None or any(not math.isfinite(value) for value in step):
                raise SolverNotConvergedError(iteration + 1, residual, CORRECTOR_TOLERANCE)
            scale = max(1.0, _norm2(step) / STEP_SCALE)
            self.u = [value - step_i / scale for value, step_i in zip(self.u, step, strict=True)]
        raise SolverNotConvergedError(CORRECTOR_MAX, last_residual, CORRECTOR_TOLERANCE)


def refine(
    mixture: Mixture,
    t_seed: float,
    p_seed: float,
    z: list[float],
    x_seed: list[float],
    y_seed: list[float],
    beta_seed: float,
    *,
    max_pressure: bool,
) -> Refined:
    """``EnvelopeExtremum.refine``: the converged temperature, pressure and compositions."""
    n = len(z)
    if len(z) != len(mixture.components):
        raise InvalidInputError(
            "z",
            f"the mixture carries {len(mixture.components)} components and z has {n} entries",
        )
    if len(x_seed) != n or len(y_seed) != n:
        raise InvalidInputError(
            "x",
            f"the seed carries {n} components, so x and y need {n} entries each; "
            f"got {len(x_seed)} and {len(y_seed)}",
        )
    total = sum(z)
    if any(value < 0.0 or not math.isfinite(value) for value in z) or abs(total - 1.0) > 1e-9:
        raise InvalidInputError("z", "the feed is not a composition")
    if not math.isfinite(t_seed) or t_seed <= 0.0:
        raise InvalidInputError("T", f"the seed temperature {t_seed} K is not a state")
    if not math.isfinite(p_seed) or p_seed <= 0.0:
        raise InvalidInputError("P", f"the seed pressure {p_seed} Pa is not a state")
    if not math.isfinite(beta_seed) or not (0.0 <= beta_seed <= 1.0):
        raise InvalidInputError("beta", f"the vapour fraction {beta_seed} is outside [0, 1]")

    filtered = any(z[i] >= SLOT_Z and x_seed[i] == 0.0 and y_seed[i] == 0.0 for i in range(n))
    slots: list[int] = [-1] * n
    seed_components = 0
    for i in range(n):
        if filtered and z[i] < SLOT_Z:
            slots[i] = -1
        else:
            slots[i] = seed_components
            seed_components += 1
    if seed_components < 2:
        raise InvalidInputError(
            "x", "the seed needs at least two components with a phase composition"
        )

    k = [1.0] * n
    split = 0.0
    x_distance = 0.0
    y_distance = 0.0
    for i in range(n):
        slot = slots[i]
        if slot >= 0 and z[i] > 0.0:
            xi = x_seed[slot]
            yi = y_seed[slot]
            if not (xi > 0.0 and yi > 0.0 and math.isfinite(xi) and math.isfinite(yi)):
                raise InvalidInputError(
                    "x",
                    f"component {i} has a non-positive or non-finite seed composition ({xi}, {yi})",
                )
            k[i] = yi / xi
            split += abs(xi - yi)
            x_distance += abs(xi - z[i])
            y_distance += abs(yi - z[i])
    if not (split > SPLIT_TOLERANCE):
        raise InvalidInputError("x", f"the two seed phases are not distinct (split {split:e})")

    beta = beta_seed
    if min(beta, 1.0 - beta) < BETA_EPSILON:
        beta = max(beta, 1.0 - beta) if y_distance < x_distance else min(beta, 1.0 - beta)

    gas_first_error = _seed_error(mixture, t_seed, p_seed, z, k, beta, gas_first=True)
    liquid_first_error = _seed_error(mixture, t_seed, p_seed, z, k, beta, gas_first=False)
    if gas_first_error == liquid_first_error:
        first, second = _states(mixture, t_seed, p_seed, z, k, beta, gas_first=True)
        gas_first = first.z >= second.z
    else:
        gas_first = gas_first_error < liquid_first_error

    if not gas_first:
        k = [1.0 / value for value in k]
        beta = 1.0 - beta

    u = [math.log(value) for value in k]
    u.append(math.log(t_seed))
    u.append(math.log(p_seed))
    corrector = _Corrector(
        mixture,
        z,
        beta,
        u,
        n if max_pressure else n + 1,
        n + 1 if max_pressure else n,
    )
    corrector.solve()

    k_final = [math.exp(value) for value in corrector.u[:n]]
    t_final = math.exp(corrector.u[n])
    p_final = math.exp(corrector.u[n + 1])
    x_raw, y_raw = _compositions(z, k_final, beta)
    liquid = _normalised(x_raw)
    vapour = _normalised(y_raw)

    liquid_out = [0.0] * n
    vapour_out = [0.0] * n
    for i in range(n):
        slot = slots[i]
        if slot >= 0:
            liquid_out[slot] = liquid[i]
            vapour_out[slot] = vapour[i]

    return Refined(
        temperature=t_final,
        pressure=p_final,
        liquid_composition=tuple(liquid_out),
        vapour_composition=tuple(vapour_out),
        k=tuple(k_final),
        vapour_fraction=corrector.beta,
    )
