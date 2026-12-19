"""``eos.span_wagner_eos_phase`` - the Span-Wagner CO2 phase state on the phase rule.

Spec: ``specs/models/eos/span_wagner_eos_phase.toml``. The phase rule and the density
solver are ``PhaseSpanWagnerEos.init``'s; the properties are the shared Span-Wagner
residual Helmholtz derivatives.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SpanWagnerEosPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import co2_phase as base

MODEL_ID = "eos.span_wagner_eos_phase"

TRIPLE_TEMPERATURE = 216.592
TRIPLE_PRESSURE = 0.51795e6
CRITICAL_PRESSURE = 7.3773e6
MOLAR_MASS = 0.0440098


def _saturation_pressure(t: float) -> float:
    if t < TRIPLE_TEMPERATURE:
        return TRIPLE_PRESSURE
    if t >= base.T_CRIT:
        return CRITICAL_PRESSURE
    theta = 1.0 - t / base.T_CRIT
    coefficients = (-7.0602087, 1.9391218, -1.6463597, -3.2995634)
    exponents = (1.0, 1.5, 2.0, 4.0)
    total = sum(c * theta**e for c, e in zip(coefficients, exponents, strict=True))
    return CRITICAL_PRESSURE * math.exp(base.T_CRIT / t * total)


def _solve_density(t: float, p: float, liquid: bool) -> float:
    tau = base.T_CRIT / t
    delta = (
        3.0
        if liquid and (tau > 1.0 or p >= CRITICAL_PRESSURE)
        else p / (base.R * t) / base.RHO_CRIT
    )
    for _ in range(100):
        res = base._residual(delta, tau)
        f = base.R * t * base.RHO_CRIT * delta * (1.0 + delta * res["alpha_delta"]) - p
        df = (
            base.R
            * t
            * base.RHO_CRIT
            * (1.0 + 2.0 * delta * res["alpha_delta"] + delta * delta * res["alpha_delta_delta"])
        )
        new_delta = delta - f / df
        if abs(new_delta - delta) < 1e-12:
            return new_delta * base.RHO_CRIT
        delta = new_delta
    return delta * base.RHO_CRIT


def _state(t: float, rho: float) -> dict[str, float]:
    delta = rho / base.RHO_CRIT
    tau = base.T_CRIT / t
    id0, id_t, id_tt = base._ideal(delta, tau)
    res = base._residual(delta, tau)
    z = 1.0 + delta * res["alpha_delta"]
    at = id_t + res["alpha_tau"]
    att = id_tt + res["alpha_tau_tau"]
    h = base.R * t * (1.0 + tau * at + delta * res["alpha_delta"])
    s = base.R * (tau * at - id0 - res["alpha"])
    cv = -base.R * tau * tau * att
    numer = 1.0 + delta * res["alpha_delta"] - delta * tau * res["alpha_delta_tau"]
    denom = 1.0 + 2.0 * delta * res["alpha_delta"] + delta * delta * res["alpha_delta_delta"]
    cp = cv + base.R * numer * numer / denom
    u = base.R * t * tau * at
    g = base.R * t * (id0 + res["alpha"] + 1.0 + delta * res["alpha_delta"])
    dp_drho = base.R * t * denom
    dp_dt = base.R * rho * numer
    sound = math.sqrt(max(0.0, cp / cv * dp_drho / MOLAR_MASS))
    jt = (t / (rho * rho) * (dp_dt / dp_drho) - 1.0 / rho) / cp
    phi = math.exp(res["alpha"] + delta * res["alpha_delta"] - math.log(z))
    return {
        "z": z,
        "h": h,
        "s": s,
        "cp": cp,
        "cv": cv,
        "u": u,
        "g": g,
        "sound": sound,
        "jt": jt,
        "dp_dt": dp_dt,
        "dp_dd": dp_drho,
        "phi": phi,
    }


def span_wagner_eos_phase(T: Q, P: Q, compressed_phase: str = "vapour") -> SpanWagnerEosPhaseResult:
    """The Span-Wagner CO2 phase state after the class's phase rules."""
    from azoth import _models_gen

    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"T": t, "P": p}.get, warnings)

    if compressed_phase not in ("liquid", "vapour"):
        raise InvalidInputError(
            "compressed_phase",
            f"{compressed_phase!r} is not a density root; use 'liquid' or 'vapour'",
        )
    requested_liquid = compressed_phase == "liquid"
    in_range = TRIPLE_TEMPERATURE <= t < base.T_CRIT
    effective_liquid = requested_liquid
    if t < base.T_CRIT:
        saturation = _saturation_pressure(t)
        if p > saturation:
            effective_liquid = True
        elif p < saturation or not in_range or not requested_liquid:
            effective_liquid = False

    rho = _solve_density(t, p, effective_liquid)
    if not math.isfinite(rho) or rho <= 0.0:
        raise SolverNotConvergedError(100, math.nan, 1.0e-12)
    state = _state(t, rho)
    published_liquid = effective_liquid if in_range else rho > 10624.9 * 0.5

    return SpanWagnerEosPhaseResult(
        z_factor=state["z"],
        molar_density=from_si(rho, "mol/m**3"),
        molar_volume=from_si(1.0 / rho, "m**3/mol"),
        pressure=from_si(p, "Pa"),
        phase_type="liquid" if published_liquid else "gas",
        enthalpy=from_si(state["h"], "J/mol"),
        entropy=from_si(state["s"], "J/(mol*K)"),
        internal_energy=from_si(state["u"], "J/mol"),
        gibbs_energy=from_si(state["g"], "J/mol"),
        cp=from_si(state["cp"], "J/(mol*K)"),
        cv=from_si(state["cv"], "J/(mol*K)"),
        sound_speed=from_si(state["sound"], "m/s"),
        jt=from_si(state["jt"], "K/Pa"),
        dp_dt=from_si(state["dp_dt"], "Pa/K"),
        dp_dd=from_si(state["dp_dd"], "J/mol"),
        fugacity_coefficient=state["phi"],
        warnings=tuple(warnings),
    )
