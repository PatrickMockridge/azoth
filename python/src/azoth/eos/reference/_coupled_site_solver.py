"""Coupled molar-volume and association-site-fraction solvers.

The four Statoil CPA variants solve the normalized density ``zeta = B/(n V)`` and the
site fractions together. Their flows differ in site basis, Jacobian strategy and
recovery/restart rules; the primitives are shared here and mirror the Rust module.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import TypedDict

from azoth.eos.cubic import Cubic
from azoth.eos.reference._association import Association, R, Rdf
from azoth.eos.reference._mixture_state import (
    PhaseState,
    ReducedParameters,
    _ge_state,
    mixture_parameters,
    phase_kij_at,
    phase_state,
    phase_state_at,
)

MAX_ITERATIONS = 100
CONVERGENCE_TOL = 1.0e-12
MAX_REL_STEP = 0.5
MAX_REL_STEP_REDUCED = 0.9
MIN_NEWTON_STEPS = 2
BROYDEN_SWITCH_TOL = 1.0e-4
STALL_RATIO = 0.3
PIVOT_GUARD = 1.0e-30

FULLY_IMPLICIT = "fully_implicit"
BROYDEN_IMPLICIT = "broyden_implicit"
FULLY_IMPLICIT_REDUCED = "fully_implicit_reduced"
REDUCED = "reduced"

COUPLED_VARIANTS = frozenset({FULLY_IMPLICIT, BROYDEN_IMPLICIT, FULLY_IMPLICIT_REDUCED, REDUCED})


@dataclass(frozen=True, slots=True)
class CoupledOutcome:
    z_factor: float | None
    ran: bool
    iterations: int
    jacobian_evals: int
    broyden_updates: int
    num_types: int
    full_sites: int

    @classmethod
    def parent(cls, full_sites: int = 0) -> CoupledOutcome:
        return cls(None, False, 0, 0, 0, 0, full_sites)


class _Basis:
    def __init__(
        self,
        full: int,
        multiplicity: list[float],
        component: list[int],
        rep: list[int],
        site_to_type: list[int],
    ) -> None:
        self.full = full
        self.sites = len(rep)
        self.multiplicity = multiplicity
        self.component = component
        self.rep = rep
        self.site_to_type = site_to_type

    @classmethod
    def full_basis(cls, association: Association) -> _Basis:
        ns = association.site_count
        return cls(
            ns,
            [1.0] * ns,
            [association.component_of_site(i) for i in range(ns)],
            list(range(ns)),
            list(range(ns)),
        )

    @classmethod
    def reduced_basis(cls, association: Association, delta_nog: list[float]) -> _Basis:
        ns = association.site_count
        site_to_type, rep, mult, component = association.site_types(delta_nog, ns)
        return cls(ns, [float(m) for m in mult], component, rep, site_to_type)

    def weights(self, x: list[float]) -> list[float]:
        return [self.multiplicity[a] * x[self.component[a]] for a in range(self.sites)]

    def expand(self, x_type: list[float]) -> list[float]:
        return [x_type[self.site_to_type[i]] for i in range(self.full)]

    def delta_matrix(self, delta_nog: list[float], g: float) -> list[float]:
        p = self.sites
        ns = self.full
        delta = [0.0] * (p * p)
        for a in range(p):
            for b in range(p):
                delta[a * p + b] = delta_nog[self.rep[a] * ns + self.rep[b]] * g
        return delta


class _Eval(TypedDict):
    v: float
    z: float
    g: float
    gcpav: float
    gdv1: float
    delta: list[float]
    red_sum: list[float]
    residual_x: list[float]
    residual_h: float
    max_residual: float
    sum_fvv: float
    f_cubic: float


class _Context:
    def __init__(
        self,
        association: Association,
        x: list[float],
        covolumes: list[float],
        basis: _Basis,
        delta_nog: list[float],
        a_mix: float,
        b_mix: float,
        b_vol: float,
        t: float,
        tc_pseudo: float,
        cubic: Cubic,
    ) -> None:
        self.association = association
        self.x = x
        self.covolumes = covolumes
        self.basis = basis
        self.delta_nog = delta_nog
        self.a_mix = a_mix
        self.b_mix = b_mix
        self.b_vol = b_vol
        self.t = t
        self.tc_pseudo = tc_pseudo
        self.cubic = cubic

    def rdf(self, v: float) -> Rdf:
        return Rdf(self.covolumes, self.x, v, self.association.rdf_form)

    def evaluate(self, zeta: float, x_type: list[float], rdf: Rdf) -> _Eval:
        p = self.basis.sites
        v = self.b_vol / zeta
        z = self.b_mix / zeta
        g = rdf.g
        gcpav = rdf.d_ln_g_dv
        gdv1 = gcpav - 1.0 / v
        delta = self.basis.delta_matrix(self.delta_nog, g)
        weights = self.basis.weights(self.x)
        red_sum = [0.0] * p
        for a in range(p):
            red_sum[a] = sum(weights[b] * delta[a * p + b] * x_type[b] for b in range(p))
        residual_x = [x_type[a] - 1.0 / (1.0 + red_sum[a] / v) for a in range(p)]
        max_residual = max(abs(value) for value in residual_x)
        c_sum = sum(weights[a] * x_type[a] * red_sum[a] for a in range(p))
        sum_fv = (c_sum / v) * gdv1
        sum_fvv = (c_sum / v) * (gdv1 * gdv1 + rdf.d2_ln_g_dv2 + 1.0 / (v * v))
        b = self.b_mix
        d1 = self.cubic.delta1
        d2 = self.cubic.delta2
        q = (z + d1 * b) * (z + d2 * b)
        f_cubic = z - z / (z - b) + self.a_mix * z / q
        residual_h = -zeta * f_cubic + 0.5 * self.b_vol * sum_fv
        max_residual = max(max_residual, abs(residual_h))
        return {
            "v": v,
            "z": z,
            "g": g,
            "gcpav": gcpav,
            "gdv1": gdv1,
            "delta": delta,
            "red_sum": red_sum,
            "residual_x": residual_x,
            "residual_h": residual_h,
            "max_residual": max_residual,
            "sum_fvv": sum_fvv,
            "f_cubic": f_cubic,
        }

    def jacobian(self, eval_: _Eval, x_type: list[float], zeta: float) -> list[float]:
        p = self.basis.sites
        dim = p + 1
        weights = self.basis.weights(self.x)
        v = eval_["v"]
        z = eval_["z"]
        deltas = eval_["delta"]
        red_sum = eval_["red_sum"]
        gcpav = eval_["gcpav"]
        gdv1 = eval_["gdv1"]
        sum_fvv = eval_["sum_fvv"]
        f_cubic = eval_["f_cubic"]
        jac = [0.0] * (dim * dim)
        dv_dzeta = -self.b_vol / (zeta * zeta)
        for a in range(p):
            xa2 = x_type[a] * x_type[a]
            for b in range(p):
                diagonal = 1.0 if a == b else 0.0
                jac[a * dim + b] = diagonal + xa2 * weights[b] * deltas[a * p + b] / v
            sum_deriv = 0.0
            for b in range(p):
                dlt = deltas[a * p + b]
                d_delta_dv = dlt * gcpav
                sum_deriv += weights[b] * x_type[b] * (d_delta_dv * v - dlt) / (v * v)
            jac[a * dim + p] = xa2 * sum_deriv * dv_dzeta
            jac[p * dim + a] = self.b_vol * weights[a] / v * gdv1 * red_sum[a]
        b_mix = self.b_mix
        d1 = self.cubic.delta1
        d2 = self.cubic.delta2
        q = (z + d1 * b_mix) * (z + d2 * b_mix)
        q_prime = 2.0 * z + self.cubic.delta_sum * b_mix
        f_prime = (
            1.0 + b_mix / ((z - b_mix) * (z - b_mix)) + self.a_mix * (q - z * q_prime) / (q * q)
        )
        d_fcpa_dv_dv = -0.5 * sum_fvv
        jac[p * dim + p] = (
            -f_cubic + z * f_prime + (self.b_vol * self.b_vol / (zeta * zeta)) * d_fcpa_dv_dv
        )
        return jac

    def initial_zeta(self) -> float:
        zeta = 2.0 / (2.0 + self.t / self.tc_pseudo)
        return min(max(zeta, 1.0e-8), 1.0 - 1.0e-8)

    def restart_zeta(self) -> float:
        return min(max(self.b_mix, 1.0e-8), 1.0 - 1.0e-8)

    def warm_up(self, zeta: float, g: float, x_type: list[float], sweeps: int) -> None:
        p = self.basis.sites
        v = self.b_vol / zeta
        x_full = self.basis.expand(x_type)
        _solve_x2(
            self.association,
            self.delta_nog,
            g,
            x_full,
            self.x,
            v,
            sweeps,
        )
        for a in range(p):
            x_type[a] = x_full[self.basis.rep[a]]


def _solve_x2(
    association: Association,
    delta_nog: list[float],
    g: float,
    x_full: list[float],
    x_comp: list[float],
    v: float,
    max_iter: int,
) -> bool:
    ns = association.site_count
    site_moles = [x_comp[association.component_of_site(j)] for j in range(ns)]
    delta = [value * g for value in delta_nog]
    iterations = 0
    err = 0.0
    while True:
        iterations += 1
        err = 0.0
        for i in range(ns):
            old = x_full[i]
            total = sum(site_moles[j] * delta[i * ns + j] * x_full[j] for j in range(ns))
            new = 1.0 / (1.0 + total / v)
            x_full[i] = new
            err += abs((old - new) / new)
        if not (err > CONVERGENCE_TOL and iterations < max_iter):
            break
    return err < CONVERGENCE_TOL


def _solve_linear(matrix: list[float], rhs: list[float], n: int) -> bool:
    for col in range(n):
        pivot_row = col
        pivot_abs = abs(matrix[col * n + col])
        for row in range(col + 1, n):
            value = abs(matrix[row * n + col])
            if value > pivot_abs:
                pivot_abs = value
                pivot_row = row
        if pivot_abs < PIVOT_GUARD:
            return False
        if pivot_row != col:
            for k in range(n):
                matrix[col * n + k], matrix[pivot_row * n + k] = (
                    matrix[pivot_row * n + k],
                    matrix[col * n + k],
                )
            rhs[col], rhs[pivot_row] = rhs[pivot_row], rhs[col]
        pivot = matrix[col * n + col]
        for row in range(col + 1, n):
            factor = matrix[row * n + col] / pivot
            for k in range(col + 1, n):
                matrix[row * n + k] -= factor * matrix[col * n + k]
            rhs[row] -= factor * rhs[col]
    for row in range(n - 1, -1, -1):
        total = rhs[row]
        for k in range(row + 1, n):
            total -= matrix[row * n + k] * rhs[k]
        rhs[row] = total / matrix[row * n + row]
    return True


def _invert_matrix(matrix: list[float], n: int) -> list[float] | None:
    work = list(matrix)
    inverse = [1.0 if i == j else 0.0 for i in range(n) for j in range(n)]
    for col in range(n):
        pivot_row = col
        pivot_abs = abs(work[col * n + col])
        for row in range(col + 1, n):
            value = abs(work[row * n + col])
            if value > pivot_abs:
                pivot_abs = value
                pivot_row = row
        if pivot_abs < PIVOT_GUARD:
            return None
        if pivot_row != col:
            for k in range(n):
                work[col * n + k], work[pivot_row * n + k] = (
                    work[pivot_row * n + k],
                    work[col * n + k],
                )
                inverse[col * n + k], inverse[pivot_row * n + k] = (
                    inverse[pivot_row * n + k],
                    inverse[col * n + k],
                )
        pivot = work[col * n + col]
        for k in range(n):
            work[col * n + k] /= pivot
            inverse[col * n + k] /= pivot
        for row in range(n):
            if row == col:
                continue
            factor = work[row * n + col]
            for k in range(n):
                work[row * n + k] -= factor * work[col * n + k]
                inverse[row * n + k] -= factor * inverse[col * n + k]
    return inverse


def _broyden_update(inverse: list[float], dx: list[float], df: list[float], n: int) -> None:
    h_df = [sum(inverse[i * n + j] * df[j] for j in range(n)) for i in range(n)]
    dx_h = [sum(dx[i] * inverse[i * n + j] for i in range(n)) for j in range(n)]
    denom = sum(dx_h[j] * df[j] for j in range(n))
    if abs(denom) < PIVOT_GUARD:
        return
    inv_denom = 1.0 / denom
    for i in range(n):
        num = (dx[i] - h_df[i]) * inv_denom
        for j in range(n):
            inverse[i * n + j] += num * dx_h[j]


def _limit_step(
    dx: list[float],
    x_type: list[float],
    zeta: float,
    p: int,
    initial: float,
    max_rel_step: float,
) -> float:
    max_step = initial
    for k in range(p):
        proposed = x_type[k] + max_step * dx[k]
        if proposed < 1.0e-15:
            limit = max_rel_step * x_type[k] / abs(dx[k])
            max_step = min(max_step, limit)
        if proposed > 1.0:
            limit = (1.0 - x_type[k]) / dx[k]
            max_step = min(max_step, max(0.1, limit))
    proposed_zeta = zeta + max_step * dx[p]
    if proposed_zeta < 1.0e-10:
        limit = max_rel_step * zeta / abs(dx[p])
        max_step = min(max_step, limit)
    if proposed_zeta > 1.0 - 1.0e-10:
        limit = (1.0 - 1.0e-10 - zeta) / dx[p]
        max_step = min(max_step, max(0.1, limit))
    if abs(dx[p]) / max(zeta, 1.0e-10) > 0.3:
        max_step = min(max_step, 0.3 * zeta / abs(dx[p]))
    return max_step


def _apply_step(x_type: list[float], zeta: float, dx: list[float], max_step: float) -> float:
    for k in range(len(x_type)):
        x_type[k] = min(max(x_type[k] + max_step * dx[k], 1.0e-15), 1.0)
    return min(max(zeta + max_step * dx[len(x_type)], 1.0e-10), 1.0 - 1.0e-10)


def _residual_vector(eval_: _Eval) -> list[float]:
    return [*eval_["residual_x"], eval_["residual_h"]]


def _start(ctx: _Context) -> tuple[float, list[float]]:
    p = ctx.basis.sites
    zeta = ctx.initial_zeta()
    x_type = [1.0] * p
    if any(not math.isfinite(value) or value <= 1.0e-15 or value >= 1.0 for value in x_type):
        x_type = [0.5] * p
        g = ctx.rdf(ctx.b_vol / zeta).g
        ctx.warm_up(zeta, g, x_type, 10)
    return zeta, x_type


def _evaluate_with_guard(ctx: _Context, zeta: float, x_type: list[float]) -> tuple[float, _Eval]:
    rdf = ctx.rdf(ctx.b_vol / zeta)
    if rdf.g < 0.0:
        zeta = 1.0
        rdf = ctx.rdf(ctx.b_vol / zeta)
    return zeta, ctx.evaluate(zeta, x_type, rdf)


def _fully_implicit(ctx: _Context) -> CoupledOutcome:
    p = ctx.basis.sites
    zeta, x_type = _start(ctx)
    iterations = 0
    jacobian_evals = 0
    converged = False
    damping = 1.0
    prev_max = math.inf
    stall_count = 0
    restart_count = 0
    ss_recovery_count = 0
    while iterations < MAX_ITERATIONS:
        iterations += 1
        zeta, eval_ = _evaluate_with_guard(ctx, zeta, x_type)
        max_residual = eval_["max_residual"]
        if max_residual < CONVERGENCE_TOL and iterations > 1:
            converged = True
            break
        if max_residual > prev_max * 0.999 and iterations > 2:
            stall_count += 1
            damping = max(0.1, damping * 0.5)
        else:
            stall_count = 0
            damping = min(1.0, damping * 1.5)
        prev_max = max_residual
        g = eval_["g"]
        if stall_count >= 4 and ss_recovery_count < 3:
            ss_recovery_count += 1
            stall_count = 0
            damping = 1.0
            ctx.warm_up(zeta, g, x_type, 5)
            continue
        if stall_count >= 6 and restart_count < 2:
            restart_count += 1
            stall_count = 0
            damping = 1.0
            prev_max = math.inf
            zeta = ctx.restart_zeta() if restart_count == 1 else min(max(0.3, 1.0e-8), 1.0 - 1.0e-8)
            x_type = [0.5] * p
            ctx.warm_up(zeta, g, x_type, 10)
            continue
        jac = ctx.jacobian(eval_, x_type, zeta)
        dx = [-value for value in _residual_vector(eval_)]
        jacobian_evals += 1
        if not _solve_linear(jac, dx, p + 1):
            if ss_recovery_count < 3:
                ss_recovery_count += 1
                ctx.warm_up(zeta, g, x_type, 10)
                continue
            break
        max_step = _limit_step(dx, x_type, zeta, p, damping, MAX_REL_STEP)
        zeta = _apply_step(x_type, zeta, dx, max_step)
    return CoupledOutcome(
        ctx.b_mix / zeta if converged else None,
        True,
        iterations,
        jacobian_evals,
        0,
        p,
        ctx.basis.full,
    )


def _broyden_or_reduced(ctx: _Context, *, reduced: bool) -> CoupledOutcome:
    p = ctx.basis.sites
    dim = p + 1
    zeta, x_type = _start(ctx)
    iterations = 0
    jacobian_evals = 0
    broyden_updates = 0
    converged = False
    restart_triggered = False
    use_broyden = False
    stall_count = 0
    prev_res_norm = math.inf
    x_old = [0.0] * dim
    residual_old = [0.0] * dim
    inverse: list[float] | None = None
    max_rel_step = MAX_REL_STEP_REDUCED if reduced else MAX_REL_STEP
    while iterations < MAX_ITERATIONS:
        iterations += 1
        zeta, eval_ = _evaluate_with_guard(ctx, zeta, x_type)
        residual = _residual_vector(eval_)
        max_residual = eval_["max_residual"]
        if max_residual < CONVERGENCE_TOL and iterations > 1:
            converged = True
            break
        if not use_broyden or iterations <= MIN_NEWTON_STEPS or max_residual > BROYDEN_SWITCH_TOL:
            jac = ctx.jacobian(eval_, x_type, zeta)
            inverse = _invert_matrix(jac, dim)
            if inverse is None:
                return CoupledOutcome(
                    None, True, iterations, jacobian_evals, broyden_updates, p, ctx.basis.full
                )
            jacobian_evals += 1
            if max_residual <= BROYDEN_SWITCH_TOL and iterations > MIN_NEWTON_STEPS:
                use_broyden = True
            stall_count = 0
        else:
            # claim-ok: test_the_coupled_paths_are_distinguishable
            assert inverse is not None
            df = [residual[i] - residual_old[i] for i in range(dim)]
            dx_prev = [x_type[i] - x_old[i] for i in range(p)]
            dx_prev.append(zeta - x_old[p])
            _broyden_update(inverse, dx_prev, df, dim)
            broyden_updates += 1
            if max_residual > prev_res_norm:
                jac = ctx.jacobian(eval_, x_type, zeta)
                inverse = _invert_matrix(jac, dim)
                if inverse is None:
                    return CoupledOutcome(
                        None,
                        True,
                        iterations,
                        jacobian_evals,
                        broyden_updates,
                        p,
                        ctx.basis.full,
                    )
                jacobian_evals += 1
                stall_count = 0
            elif max_residual > prev_res_norm * STALL_RATIO:
                stall_count += 1
                if stall_count >= 2:
                    jac = ctx.jacobian(eval_, x_type, zeta)
                    inverse = _invert_matrix(jac, dim)
                    if inverse is None:
                        return CoupledOutcome(
                            None,
                            True,
                            iterations,
                            jacobian_evals,
                            broyden_updates,
                            p,
                            ctx.basis.full,
                        )
                    jacobian_evals += 1
                    stall_count = 0
            else:
                stall_count = 0
        # claim-ok: test_the_coupled_paths_are_distinguishable
        assert inverse is not None
        prev_res_norm = max_residual
        for i in range(p):
            x_old[i] = x_type[i]
        x_old[p] = zeta
        residual_old = list(residual)
        dx = [-sum(inverse[i * dim + j] * residual[j] for j in range(dim)) for i in range(dim)]
        max_step = _limit_step(dx, x_type, zeta, p, 1.0, max_rel_step)
        zeta = _apply_step(x_type, zeta, dx, max_step)
        if iterations > 20 and max_residual > 0.1 and not restart_triggered:
            restart_triggered = True
            use_broyden = False
            zeta = ctx.restart_zeta()
            x_type = [0.5] * p
    return CoupledOutcome(
        ctx.b_mix / zeta if converged else None,
        True,
        iterations,
        jacobian_evals,
        broyden_updates,
        p,
        ctx.basis.full,
    )


def _fully_implicit_reduced(ctx: _Context) -> CoupledOutcome:
    p = ctx.basis.sites
    zeta, x_type = _start(ctx)
    iterations = 0
    jacobian_evals = 0
    converged = False
    restart_triggered = False
    while iterations < MAX_ITERATIONS:
        iterations += 1
        zeta, eval_ = _evaluate_with_guard(ctx, zeta, x_type)
        max_residual = eval_["max_residual"]
        if max_residual < CONVERGENCE_TOL and iterations > 1:
            converged = True
            break
        jac = ctx.jacobian(eval_, x_type, zeta)
        jacobian_evals += 1
        dx = [-value for value in _residual_vector(eval_)]
        if not _solve_linear(jac, dx, p + 1):
            return CoupledOutcome(None, True, iterations, jacobian_evals, 0, p, ctx.basis.full)
        max_step = _limit_step(dx, x_type, zeta, p, 1.0, MAX_REL_STEP)
        zeta = _apply_step(x_type, zeta, dx, max_step)
        if iterations > 20 and max_residual > 0.1 and not restart_triggered:
            restart_triggered = True
            zeta = ctx.restart_zeta()
            x_type = [0.5] * p
    return CoupledOutcome(
        ctx.b_mix / zeta if converged else None,
        True,
        iterations,
        jacobian_evals,
        0,
        p,
        ctx.basis.full,
    )


def solve_coupled(
    reduced: ReducedParameters,
    kij: tuple[tuple[float, ...], ...],
    x: list[float],
    *,
    liquid: bool,
    variant: str,
) -> CoupledOutcome:
    """Run one of the coupled solvers, or report that the parent path applies."""
    if variant not in COUPLED_VARIANTS:
        raise ValueError(f"unknown coupled solver {variant!r}")
    association = reduced.association
    if association is None:
        return CoupledOutcome.parent()
    ns = association.site_count
    if ns == 0 or not liquid:
        return CoupledOutcome.parent(ns)
    alpha_mix, b_der = _ge_state(reduced, x)
    kij_eff = phase_kij_at(reduced, kij, x)
    a_mix, b_mix = mixture_parameters(reduced.a, reduced.b, kij_eff, x, alpha_mix, b_der)
    if b_mix <= 0.0:
        return CoupledOutcome.parent(ns)
    r_t = R * reduced.t_kelvin
    pressure = reduced.pressure
    covolumes = [b * r_t / pressure for b in reduced.b]
    delta_nog = association.delta_nog_matrix(covolumes, reduced.t_kelvin)
    if variant in {FULLY_IMPLICIT_REDUCED, REDUCED}:
        basis = _Basis.reduced_basis(association, delta_nog)
        if basis.sites == 0 or basis.sites == ns:
            return CoupledOutcome.parent(ns)
    else:
        basis = _Basis.full_basis(association)
    tc_pseudo = sum(
        xi * (reduced.t_kelvin / tr) for xi, tr in zip(x, reduced.reduced_temperatures, strict=True)
    )
    ctx = _Context(
        association,
        x,
        covolumes,
        basis,
        delta_nog,
        a_mix,
        b_mix,
        b_mix * r_t / pressure,
        reduced.t_kelvin,
        tc_pseudo,
        reduced.cubic,
    )
    if variant == FULLY_IMPLICIT:
        return _fully_implicit(ctx)
    if variant == FULLY_IMPLICIT_REDUCED:
        return _fully_implicit_reduced(ctx)
    return _broyden_or_reduced(ctx, reduced=variant == REDUCED)


def coupled_phase_state(
    reduced: ReducedParameters,
    kij: tuple[tuple[float, ...], ...],
    x: list[float],
    *,
    liquid: bool,
    variant: str,
) -> PhaseState:
    """One phase's state through a coupled solver, or the parent nested path."""
    if reduced.volume_translation:
        return phase_state(reduced, kij, x, liquid=liquid, site_solver="nested")
    outcome = solve_coupled(reduced, kij, x, liquid=liquid, variant=variant)
    if outcome.z_factor is not None:
        return phase_state_at(reduced, kij, x, outcome.z_factor, site_solver="nested")
    return phase_state(reduced, kij, x, liquid=liquid, site_solver="nested")
