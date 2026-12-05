"""``eos.pt_phase_envelope`` - the Michelsen natural-parameter phase envelope.

Spec: ``specs/models/eos/pt_phase_envelope.toml``

The envelope is traced as two independent natural-parameter continuations - the
bubble branch at a tiny vapour fraction and the dew branch at one minus it - each
bootstrapped at a low pressure where its K-values are far from one, then continued
upward until the two phases have nearly collapsed onto one another. The ``N+2``
unknowns ``(ln K_i, ln T, ln P)`` satisfy ``N`` isofugacity equations, one material
balance, and one specification equation.

The critical point is *computed* rather than refined out of the trace: at the critical
point of the isopleth the two phases have the feed's composition, which is the problem
``azoth.eos.critical_point`` solves by the Heidemann-Khalil construction. The rust kernel
carries the measurement that rules the alternative out; this is the same arithmetic.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.numerics import divide
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Phase, PtPhaseEnvelopeResult
from azoth.core.units import Q, from_si, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import (
    WILSON_CONSTANT,
    phase_derivatives,
    phase_state,
    reduced_parameters,
    wilson_saturation_pressures,
)
from azoth.eos.reference.critical_point import critical_point
from azoth.eos.reference.pt_flash import pt_flash

MODEL_ID = "eos.pt_phase_envelope"

BUBBLE_BETA = 1.0e-10
DEW_BETA = 1.0 - 1.0e-10
D_TMAX = 10.0
D_PMAX = 10.0e5
MAX_PRESSURE = 1000.0e5
NEWTON_TOL = 1.0e-5
NEWTON_MAX = 50

#: The number of continuation points that pin pressure as the specification.
PRESSURE_SPEC_POINTS = 5
HISTORY_LEN = 4


def _solve_linear(a: list[list[float]], b: list[float]) -> list[float] | None:
    """``A x = b`` by Gaussian elimination with partial pivoting, in place."""
    n = len(b)
    for col in range(n):
        pivot = col
        for row in range(col + 1, n):
            if abs(a[row][col]) > abs(a[pivot][col]):
                pivot = row
        if abs(a[pivot][col]) < 1.0e-15:
            return None
        a[col], a[pivot] = a[pivot], a[col]
        b[col], b[pivot] = b[pivot], b[col]
        for row in range(col + 1, n):
            factor = a[row][col] / a[col][col]
            for j in range(col, n):
                a[row][j] -= factor * a[col][j]
            b[row] -= factor * b[col]
    x = [0.0] * n
    for row in range(n - 1, -1, -1):
        s = b[row]
        for j in range(row + 1, n):
            s -= a[row][j] * x[j]
        x[row] = s / a[row][row]
    return x


def _compositions(z: list[float], k: list[float], beta: float) -> tuple[list[float], list[float]]:
    n = len(z)
    x = [0.0] * n
    y = [0.0] * n
    for i in range(n):
        d = 1.0 - beta + beta * k[i]
        x[i] = z[i] / d
        y[i] = k[i] * x[i]
    return x, y


def _point(
    mixture: Mixture,
    u: list[float],
    beta: float,
    z: list[float],
    last: tuple[int, float],
    *,
    want_jacobian: bool,
    form: str = "exact",
) -> tuple[list[float], list[list[float]] | None]:
    """The residuals, and on request their analytic Jacobian.

    ``last`` is ``(index, value)``: the continuation's specification equation, pinning
    ``u[index]`` to that value.

    The rust kernel carries the derivation; this is the same arithmetic. Two things it says
    that this repeats because they are what makes the two agree:

    **The states are evaluated at normalised compositions.** ``K_i = y_i/x_i`` fixes the *ratio*,
    so ``z_i/(1 - beta + beta K_i)`` sums to one only when the material balance already holds,
    and ``phase_state`` builds ``a_mix``/``b_mix`` from the vector it is given - which the cubic
    is not invariant under. The raw sums are kept for the material-balance row, which *is* their
    difference: the Rachford-Rice residual, identically zero if normalised.

    **The composition derivatives are on the simplex**, because ``phase_derivatives``'
    ``d_ln_phi_dn`` is: its contract is mole numbers at unit total, and its Gibbs-Duhem sum holds
    only at a normalised composition. The material-balance row is the exception and uses the raw
    derivatives, because that row differentiates the raw sums.
    """
    n = len(z)
    k = [math.exp(lnk) for lnk in u[:n]]
    t = math.exp(u[n])
    p = math.exp(u[n + 1])
    x_raw, y_raw = _compositions(z, k, beta)
    x = _normalised(x_raw)
    y = _normalised(y_raw)
    reduced = reduced_parameters(mixture, t, p)
    liquid = phase_state(reduced, mixture.effective_kij(reduced.t_kelvin), x, liquid=True)
    vapour = phase_state(reduced, mixture.effective_kij(reduced.t_kelvin), y, liquid=False)
    f = [0.0] * (n + 2)
    for i in range(n):
        f[i] = u[i] - liquid.ln_phi[i] + vapour.ln_phi[i]
    f[n] = sum(y_raw) - sum(x_raw)
    f[n + 1] = u[last[0]] - last[1]

    if not want_jacobian:
        return f, None

    factor = [beta * k[i] / (1.0 - beta + beta * k[i]) for i in range(n)]

    liquid_derivatives = phase_derivatives(
        reduced, mixture.effective_kij(reduced.t_kelvin), x, liquid.z, temperature=t, pressure=p
    )
    vapour_derivatives = phase_derivatives(
        reduced, mixture.effective_kij(reduced.t_kelvin), y, vapour.z, temperature=t, pressure=p
    )

    m_dim = n + 2
    jac = [[0.0] * m_dim for _ in range(m_dim)]
    if form == "upstream_raw":
        # ``SysNewtonRhapsonPhaseEnvelope.setJac``: the raw dX/dlnK only. The extremum
        # corrector builds its tangent from this matrix, so it must not carry the
        # normalisation cross-terms the exact form above adds.
        raw_dx = [-x_raw[i] * factor[i] for i in range(n)]
        raw_dy = [y_raw[i] * (1.0 - factor[i]) for i in range(n)]
        for i in range(n):
            for j in range(n):
                jac[i][j] = (
                    (1.0 if i == j else 0.0)
                    + vapour_derivatives.d_ln_phi_dn[i][j] * raw_dy[j]
                    - liquid_derivatives.d_ln_phi_dn[i][j] * raw_dx[j]
                )
            jac[i][n] = t * (vapour_derivatives.d_ln_phi_dt[i] - liquid_derivatives.d_ln_phi_dt[i])
            jac[i][n + 1] = p * (
                vapour_derivatives.d_ln_phi_dp[i] - liquid_derivatives.d_ln_phi_dp[i]
            )
            jac[n][i] = raw_dy[i] - raw_dx[i]
    else:
        dx = [
            [x[i] * factor[m] * (x[m] - (1.0 if i == m else 0.0)) for m in range(n)]
            for i in range(n)
        ]
        dy = [
            [
                y[i] * ((1.0 - factor[i]) * (1.0 if i == m else 0.0) - y[m] * (1.0 - factor[m]))
                for m in range(n)
            ]
            for i in range(n)
        ]
        for i in range(n):
            for j in range(n):
                d_vapour = sum(vapour_derivatives.d_ln_phi_dn[i][mm] * dy[mm][j] for mm in range(n))
                d_liquid = sum(liquid_derivatives.d_ln_phi_dn[i][mm] * dx[mm][j] for mm in range(n))
                jac[i][j] = (1.0 if i == j else 0.0) + d_vapour - d_liquid
            jac[i][n] = t * (vapour_derivatives.d_ln_phi_dt[i] - liquid_derivatives.d_ln_phi_dt[i])
            jac[i][n + 1] = p * (
                vapour_derivatives.d_ln_phi_dp[i] - liquid_derivatives.d_ln_phi_dp[i]
            )
        for j in range(n):
            jac[n][j] = y_raw[j] * (1.0 - factor[j]) + x_raw[j] * factor[j]
    jac[n + 1][last[0]] = 1.0
    return f, jac


def _residual(
    mixture: Mixture,
    u: list[float],
    beta: float,
    z: list[float],
    last: tuple[int, float],
) -> list[float]:
    """The residuals alone, for the callers that do not need the Jacobian."""
    return _point(mixture, u, beta, z, last, want_jacobian=False)[0]


def _jacobian(
    mixture: Mixture,
    u: list[float],
    beta: float,
    z: list[float],
    last: tuple[int, float],
) -> list[list[float]]:
    """The analytic Jacobian alone. The rust kernel carries its derivation."""
    jac = _point(mixture, u, beta, z, last, want_jacobian=True)[1]
    if jac is None:
        raise InvalidInputError(
            "jacobian", "the analytic Jacobian was requested and the point returned none"
        )
    return jac


def _normalised(values: list[float]) -> list[float]:
    """A copy of a vector scaled to sum to one."""
    out = list(values)
    total = sum(out)
    return [value / total for value in out] if total > 0.0 else out


def _norm2(v: list[float]) -> float:
    return math.sqrt(sum(x * x for x in v))


def _clamp_state(u: list[float], n: int) -> None:
    for i in range(n):
        if not math.isfinite(u[i]):
            u[i] = 0.0
        u[i] = max(-20.0, min(20.0, u[i]))
    if not math.isfinite(u[n]):
        u[n] = math.log(300.0)
    if not math.isfinite(u[n + 1]):
        u[n + 1] = math.log(1.0e5)
    t = max(10.0, min(2000.0, math.exp(u[n])))
    p = max(1.0, min(MAX_PRESSURE * 1.5, math.exp(u[n + 1])))
    u[n] = math.log(t)
    u[n + 1] = math.log(p)


def _newton(
    mixture: Mixture,
    u: list[float],
    beta: float,
    z: list[float],
    last: tuple[int, float],
) -> tuple[list[float], int]:
    u = u.copy()
    for iters in range(1, NEWTON_MAX + 1):
        f = _residual(mixture, u, beta, z, last)
        jac = _jacobian(mixture, u, beta, z, last)
        norm = _norm2(f)
        if norm < NEWTON_TOL:
            return u, iters
        b = f.copy()
        dx = _solve_linear(jac, b)
        if dx is None or any(not math.isfinite(d) for d in dx):
            raise SolverNotConvergedError(iters, norm, NEWTON_TOL)
        step = 1.0
        nxt = u.copy()
        for _ in range(24):
            for i, ui in enumerate(u):
                nxt[i] = ui - step * dx[i]
            _clamp_state(nxt, len(z))
            fnext = _residual(mixture, nxt, beta, z, last)
            if _norm2(fnext) < norm:
                break
            step *= 0.5
        u = nxt
    raise SolverNotConvergedError(
        NEWTON_MAX, _norm2(_residual(mixture, u, beta, z, last)), NEWTON_TOL
    )


def _critical(mixture: Mixture, z: list[float]) -> tuple[float, float] | None:
    """The envelope's critical point, computed rather than refined out of the trace.

    The critical point of the isopleth at ``z`` is the state where the two phases become one,
    and there both have the feed's composition - which is exactly the mixture critical point
    ``azoth.eos.critical_point`` solves. The alternative, which this replaced, was to Newton
    ``sum_i (ln K_i)^2 = 0`` beside the isofugacity rows from wherever the trace came closest,
    and it does not compute anything: at every ``K_i = 1`` the two phases have the same
    composition, so the isofugacity rows reduce to ``ln phi^V_i - ln phi^L_i``, which vanishes
    wherever the cubic has a single root. The system is satisfied on a two-parameter *family*
    near criticality, not at a point; measured at three separate states, all three residuals
    were exactly zero and the Newton returned its seed. Where the seed is off that family the
    iteration does move, and then it is unreliable: measured across five compositions of
    methane/n-butane it returned ``42.74 K`` on one branch against Heidemann-Khalil's
    ``275.62 K``.

    The rust kernel carries the measurement; this is the same arithmetic.
    """
    try:
        point = critical_point(mixture, z)
    except Exception:
        return None
    return (point.tc.to_base_units().magnitude, point.pc.to_base_units().magnitude)


def _sensitivity(
    mixture: Mixture, u: list[float], beta: float, z: list[float], speceq: int
) -> list[float]:
    n = len(z)
    jac = _jacobian(mixture, u, beta, z, (speceq, u[speceq]))
    e = [0.0] * (n + 2)
    e[n + 1] = 1.0
    dxds = _solve_linear(jac, e)
    if dxds is None:
        raise SolverNotConvergedError(0, math.nan, NEWTON_TOL)
    return dxds


def _find_spec(dxds: list[float], n: int) -> int:
    return n if abs(dxds[n]) >= abs(dxds[n + 1]) else n + 1


def _cubic_predict(history: list[list[float]], speceq: int, sny: float) -> list[float]:
    m = len(history[0])
    s = [h[speceq] for h in history]
    vandermonde = [[0.0] * HISTORY_LEN for _ in range(HISTORY_LEN)]
    for i, si in enumerate(s):
        vandermonde[i][0] = 1.0
        vandermonde[i][1] = si
        vandermonde[i][2] = si * si
        vandermonde[i][3] = si * si * si
    result = [0.0] * m
    for j in range(m):
        v = [h[j] for h in history]
        coeffs = _solve_linear([row.copy() for row in vandermonde], v.copy())
        if coeffs is None:
            coeffs = [v[3], 0.0, 0.0, 0.0]
        result[j] = coeffs[0] + sny * (coeffs[1] + sny * (coeffs[2] + sny * coeffs[3]))
    return result


def _light_heavy(mixture: Mixture) -> tuple[int, int]:
    lc = 0
    hc = 0
    for i, c in enumerate(mixture.components):
        if c.Tc.to_base_units().magnitude < mixture.components[lc].Tc.to_base_units().magnitude:
            lc = i
        if c.Tc.to_base_units().magnitude > mixture.components[hc].Tc.to_base_units().magnitude:
            hc = i
    return lc, hc


def _wilson_temperature(mixture: Mixture, pressure: float, z: list[float], beta: float) -> float:
    n = len(z)
    lc, hc = _light_heavy(mixture)
    idx = lc if beta < 0.5 else hc
    c = mixture.components[idx]
    ln_p_ratio = math.log(pressure / c.Pc.to_base_units().magnitude)
    t = (
        c.Tc.to_base_units().magnitude
        * WILSON_CONSTANT
        * (1.0 + c.omega)
        / (WILSON_CONSTANT * (1.0 + c.omega) - ln_p_ratio)
    )
    told = 0.0
    for _ in range(1000):
        psat = wilson_saturation_pressures(mixture.components, t)
        kwil = [ps / pressure for ps in psat]
        s = 0.0
        dsdt = 0.0
        for i in range(n):
            ci = mixture.components[i]
            dlnkdt = WILSON_CONSTANT * (1.0 + ci.omega) * ci.Tc.to_base_units().magnitude / (t * t)
            if beta < 0.5:
                s += z[i] * kwil[i]
                dsdt += z[i] * kwil[i] * dlnkdt
            else:
                s += divide(z[i], kwil[i])
                dsdt -= divide(z[i], kwil[i]) * dlnkdt
        s -= 1.0
        if abs(divide(s, dsdt)) > 0.1 * t:
            t -= 0.001 * divide(s, dsdt)
        else:
            t -= divide(s, dsdt)
        if abs(t - told) < 1e-5:
            break
        told = t
    return t


def _trace_branch(
    mixture: Mixture, pressure: float, z: list[float], beta: float
) -> tuple[
    list[float], list[float], tuple[float, float], tuple[float, float], tuple[float, float] | None
]:
    spec = _models_gen.model(MODEL_ID)
    max_iterations = spec["algorithm"]["max_iterations"]
    n = len(z)
    lc, hc = _light_heavy(mixture)

    start_t = _wilson_temperature(mixture, pressure, z, beta)
    psat = wilson_saturation_pressures(mixture.components, start_t)
    u = [math.log(ps / pressure) for ps in psat] + [math.log(start_t), math.log(pressure)]

    speceq = n + 1
    specval = u[speceq]
    t_vec: list[float] = []
    p_vec: list[float] = []
    cricondenbar = (start_t, pressure)
    cricondentherm = (start_t, pressure)
    stopped: tuple[float, float] | None = None
    history: list[list[float]] = []
    dxds: list[float] = [0.0] * (n + 2)
    ds = 0.1
    last_iters = 2

    u, _ = _newton(mixture, u, beta, z, (speceq, specval))

    for _ in range(max_iterations):
        t = math.exp(u[n])
        pv = math.exp(u[n + 1])
        k = [math.exp(lnk) for lnk in u[:n]]

        if t > cricondentherm[0]:
            cricondentherm = (t, pv)
        if pv > cricondenbar[1]:
            cricondenbar = (t, pv)

        if k[lc] < 1.05 and k[hc] > 0.95:
            stopped = (t, pv)
            break

        t_vec.append(t)
        p_vec.append(pv)
        history.append(u.copy())
        if len(history) > HISTORY_LEN:
            history.pop(0)

        if pv > MAX_PRESSURE:
            break

        if len(t_vec) <= PRESSURE_SPEC_POINTS:
            speceq = n + 1
            dxds = _sensitivity(mixture, u, beta, z, speceq)
            ds = 0.1 / dxds[n + 1]
            for i, d in enumerate(dxds):
                u[i] += d * ds
            specval = u[n + 1]
        else:
            speceq = _find_spec(dxds, n)
            sign = 1.0 if dxds[speceq] >= 0.0 else -1.0
            ds = sign * abs(ds)
            dxds = _sensitivity(mixture, u, beta, z, speceq)
            if last_iters > 6:
                ds *= 0.5
            elif last_iters < 3:
                ds *= 1.1
            elif last_iters == 4:
                ds *= 0.9
            elif last_iters > 4:
                ds *= 0.7
            ds = (1.0 if ds >= 0.0 else -1.0) * abs(ds)
            t_cur = math.exp(u[n])
            p_cur = math.exp(u[n + 1])
            if abs(dxds[n]) * abs(ds) > math.log(1.0 + D_TMAX / t_cur):
                ds = (1.0 if ds >= 0.0 else -1.0) * math.log(1.0 + D_TMAX / t_cur) / abs(dxds[n])
            if abs(dxds[n + 1]) * abs(ds) > math.log(1.0 + D_PMAX / p_cur):
                ds = (
                    (1.0 if ds >= 0.0 else -1.0) * math.log(1.0 + D_PMAX / p_cur) / abs(dxds[n + 1])
                )
            if len(history) == HISTORY_LEN:
                sny = ds * dxds[speceq] + history[HISTORY_LEN - 1][speceq]
                u = _cubic_predict(history, speceq, sny)
                specval = sny
            else:
                for i, d in enumerate(dxds):
                    u[i] += d * ds
                specval = u[speceq]

        _clamp_state(u, n)
        predicted = u.copy()
        solved = False
        for _ in range(8):
            try:
                u, iters = _newton(mixture, u, beta, z, (speceq, specval))
                last_iters = iters
                solved = True
                break
            except SolverNotConvergedError:
                ds *= 0.5
                prev = history[-1] if history else predicted
                for i, d in enumerate(dxds):
                    u[i] = prev[i] + d * ds
                specval = u[speceq]
        if not solved:
            break

    return t_vec, p_vec, cricondenbar, cricondentherm, stopped


#: NeqSim `RobustPhaseEnvelope`'s own window and resolution: 150-500 K, 1-400 bar,
#: 60 x 60 grid points and 24 bisections. The class is the fallback when the
#: continuation cannot answer; these are its defaults, not a choice made here.
_GRID_T_MIN = 150.0
_GRID_T_MAX = 500.0
_GRID_T_STEPS = 60
_GRID_P_MIN = 1.0e5
_GRID_P_MAX = 400.0e5
_GRID_P_STEPS = 60
_GRID_BISECTIONS = 24


def _two_phase_at(mixture: Mixture, z: list[float], t: float, p: float) -> bool:
    """Whether the feed splits at ``(T, P)``, as ``RobustPhaseEnvelope.isTwoPhase`` asks it.

    A flash that throws is treated as single phase, which is the class's own catch.
    """
    try:
        flash = pt_flash(mixture, quantity(t, "K"), quantity(p, "Pa"), z)
    except Exception:  # the class catches every flash failure the same way
        return False
    return flash.phase is Phase.TWO_PHASE


def _bisect_boundary(
    mixture: Mixture,
    z: list[float],
    t: float,
    inside: float,
    outside: float,
) -> float:
    """Refine a boundary pressure between a two-phase and a single-phase pressure."""
    for _ in range(_GRID_BISECTIONS):
        mid = 0.5 * (inside + outside)
        if _two_phase_at(mixture, z, t, mid):
            inside = mid
        else:
            outside = mid
    return 0.5 * (inside + outside)


def _boundaries_at(
    mixture: Mixture, z: list[float], t: float, pressures: list[float]
) -> tuple[float, float] | None:
    """The lower and upper two-phase pressures at ``t``, or ``None`` if single phase."""
    flags = [_two_phase_at(mixture, z, t, p) for p in pressures]
    if not any(flags):
        return None
    first = flags.index(True)
    last = len(flags) - 1 - flags[::-1].index(True)
    lower = (
        pressures[0]
        if first == 0
        else _bisect_boundary(mixture, z, t, pressures[first], pressures[first - 1])
    )
    upper = (
        pressures[-1]
        if last == len(pressures) - 1
        else _bisect_boundary(mixture, z, t, pressures[last], pressures[last + 1])
    )
    return lower, upper


def _robust_grid(
    mixture: Mixture, z: list[float]
) -> tuple[
    tuple[list[float], list[float], tuple[float, float], tuple[float, float], None],
    tuple[list[float], list[float], tuple[float, float], tuple[float, float], None],
    int,
]:
    """The direct-flash envelope: upper and lower boundaries, cricondenbar, cricondentherm.

    ``RobustPhaseEnvelope``'s algorithm, at its own parameters. It answers a boundary and
    reports no critical point; the cricondenbar is resampled over one coarse step on each
    side, and the cricondentherm is bisected to the first single-phase temperature above
    the highest two-phase one.
    """
    pressures = [
        _GRID_P_MIN + (_GRID_P_MAX - _GRID_P_MIN) * i / (_GRID_P_STEPS - 1)
        for i in range(_GRID_P_STEPS)
    ]
    step = (_GRID_T_MAX - _GRID_T_MIN) / (_GRID_T_STEPS - 1)
    lower_t: list[float] = []
    lower_p: list[float] = []
    upper_t: list[float] = []
    upper_p: list[float] = []
    best_t = _GRID_T_MIN
    best_p = 0.0
    last_two_phase_t: float | None = None
    first_single_phase_t: float | None = None

    for i in range(_GRID_T_STEPS):
        t = _GRID_T_MIN + i * step
        boundaries = _boundaries_at(mixture, z, t, pressures)
        if boundaries is None:
            if last_two_phase_t is not None and first_single_phase_t is None:
                first_single_phase_t = t
            continue
        lower, upper = boundaries
        lower_t.append(t)
        lower_p.append(lower)
        upper_t.append(t)
        upper_p.append(upper)
        last_two_phase_t = t
        if upper > best_p:
            best_t, best_p = t, upper

    if last_two_phase_t is None:
        raise SolverNotConvergedError(0, math.nan, NEWTON_TOL)

    def upper_only(t: float) -> float | None:
        boundaries = _boundaries_at(mixture, z, t, pressures)
        return None if boundaries is None else boundaries[1]

    # `refineCricondenbar`: resample the upper boundary over +/- one coarse step.
    low = max(_GRID_T_MIN, best_t - step)
    high = min(_GRID_T_MAX, best_t + step)
    cricondenbar_t, cricondenbar_p = best_t, best_p
    for k in range(13):
        t = low + (high - low) * k / 12.0
        u = upper_only(t)
        if u is not None and u > cricondenbar_p:
            cricondenbar_t, cricondenbar_p = t, u

    # `refineCricondentherm`: bisect between the last two-phase temperature and the first
    # single-phase temperature above it.
    cricondentherm_t = last_two_phase_t
    cricondentherm_p = upper_only(last_two_phase_t)
    if cricondentherm_p is not None and first_single_phase_t is not None:
        a = last_two_phase_t
        b = first_single_phase_t
        for _ in range(_GRID_BISECTIONS):
            mid = 0.5 * (a + b)
            u = upper_only(mid)
            if u is None:
                b = mid
            else:
                a = mid
                cricondentherm_p = u
        cricondentherm_t = a
    if cricondentherm_p is None:
        raise SolverNotConvergedError(0, math.nan, NEWTON_TOL)

    bubble = (
        lower_t,
        lower_p,
        (cricondenbar_t, cricondenbar_p),
        (cricondentherm_t, cricondentherm_p),
        None,
    )
    dew = (
        upper_t,
        upper_p,
        (cricondenbar_t, cricondenbar_p),
        (cricondentherm_t, cricondentherm_p),
        None,
    )
    return bubble, dew, _GRID_T_STEPS * _GRID_P_STEPS


def pt_phase_envelope(mixture: Mixture, P: Q, z: list[float]) -> PtPhaseEnvelopeResult:
    """The PT phase envelope of a mixture of composition ``z``, traced from ``P``.

    ``cricondenbar`` and ``cricondentherm`` are the trace's, and the critical point is
    ``azoth.eos.critical_point``'s; ``residual`` is the gap between where the two branches
    stopped, which is the trace's own statement about having reached the critical point.

    Raises:
        InvalidInputError: if the mixture has one component, or if ``z`` is not a
            composition.
        OutOfRangeError: if ``P`` is not positive.
        SolverNotConvergedError: if a branch's continuation hits its cap.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    pressure = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"P": pressure}.get, warnings)

    n = len(mixture)
    if n < 2:
        raise InvalidInputError(
            "components",
            "a phase envelope needs two phases with different compositions, and one "
            "component cannot have them. A pure component's envelope is its "
            "vapour-pressure curve, which `eos.pure_saturation` computes.",
        )
    if len(z) != n:
        raise InvalidInputError("z", f"a composition for {n} components has {len(z)} entries")
    if any(not math.isfinite(value) for value in z):
        bad = next(index for index, value in enumerate(z) if not math.isfinite(value))
        raise InvalidInputError("z", f"z[{bad}] is {z[bad]} but a mole fraction must be finite")
    # **Before the continuation reads it**, as `phase_boundary::check_composition` does on
    # the Rust side: a zero vector otherwise reaches a ratio and is reported as a division
    # rather than as the composition it is not.
    if any(value < 0.0 for value in z):
        bad = next(index for index, value in enumerate(z) if value < 0.0)
        raise InvalidInputError("z", f"z[{bad}] is {z[bad]} but a mole fraction cannot be negative")
    if abs(sum(z) - 1.0) > 1.0e-09:
        raise InvalidInputError(
            "z",
            f"the composition sums to {sum(z)}, not to one. Renormalising it here would "
            f"make a caller's error invisible in every number downstream, so it is "
            f"refused instead",
        )

    grid_used = False
    try:
        bubble = _trace_branch(mixture, pressure, list(z), BUBBLE_BETA)
        dew = _trace_branch(mixture, pressure, list(z), DEW_BETA)
    except SolverNotConvergedError:
        bubble, dew, grid_evaluations = _robust_grid(mixture, list(z))
        grid_used = True

    critical: tuple[float, float] | None
    if grid_used:
        # `RobustPhaseEnvelope` reports no critical point; it has no trace to refine.
        cricondenbar = bubble[2]
        cricondentherm = bubble[3]
        critical = (math.nan, math.nan)
        residual = math.nan
        iterations = grid_evaluations
    else:
        cricondenbar = bubble[2] if bubble[2][1] >= dew[2][1] else dew[2]
        cricondentherm = bubble[3] if bubble[3][0] >= dew[3][0] else dew[3]

        # **The critical point is computed, not read off the trace**, and it is one point: the
        # two phases become one there, so a branch cannot have its own. It is computed only when
        # a branch actually ran into the critical region; a trace that never got near it reports
        # where it stopped rather than a critical point it never found.
        critical = _critical(mixture, list(z)) if (bubble[4] or dew[4]) else None
        critical = critical or bubble[4] or dew[4]
        if critical is None:
            critical = (bubble[0][-1], bubble[1][-1]) if bubble[0] else (math.nan, math.nan)

        # The residual is how far apart the two branches stopped. They approach the critical
        # point from opposite sides, so the gap is the width of the bracket they put around it.
        residual = abs(bubble[4][0] - dew[4][0]) if (bubble[4] and dew[4]) else math.nan
        iterations = len(bubble[0]) + len(dew[0])

    return PtPhaseEnvelopeResult(
        dew_temperature=tuple(from_si(_v, "K") for _v in tuple(dew[0])),
        dew_pressure=tuple(from_si(_v, "Pa") for _v in tuple(dew[1])),
        bubble_temperature=tuple(from_si(_v, "K") for _v in tuple(bubble[0])),
        bubble_pressure=tuple(from_si(_v, "Pa") for _v in tuple(bubble[1])),
        cricondenbar_temperature=from_si(cricondenbar[0], "K"),
        cricondenbar_pressure=from_si(cricondenbar[1], "Pa"),
        cricondentherm_temperature=from_si(cricondentherm[0], "K"),
        cricondentherm_pressure=from_si(cricondentherm[1], "Pa"),
        critical_temperature=from_si(critical[0], "K"),
        critical_pressure=from_si(critical[1], "Pa"),
        iterations=iterations,
        residual=from_si(residual, "K"),
        warnings=tuple(warnings),
    )
