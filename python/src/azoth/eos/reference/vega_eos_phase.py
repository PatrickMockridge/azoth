"""``eos.vega_eos_phase`` - the Vega helium phase state on the requested root.

Spec: ``specs/models/eos/vega_eos_phase.toml``. The density solver is ``Vega.DensityVega``'s
gas or liquid flag, and the phase's published Z and fugacity coefficient use NeqSim's
base gas constant 8.3144621 beside the equation's 8.314472.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import VegaEosPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import helium_phase as base

MODEL_ID = "eos.vega_eos_phase"

RHO_CRIT_MOL_PER_L = 17.3837
NEQSIM_R = 8.3144621
MOLAR_MASS = 0.004002602


def _pressure_and_derivative_kpa(t: float, density_mol_per_l: float) -> tuple[float, float]:
    delta = density_mol_per_l / RHO_CRIT_MOL_PER_L
    tau = base.T_CRIT / t
    res = base._residual(delta, tau)
    z = 1.0 + delta * res["alpha_delta"]
    pressure = density_mol_per_l * base.R * t * z
    derivative = (
        base.R
        * t
        * (1.0 + 2.0 * delta * res["alpha_delta"] + delta * delta * res["alpha_delta_delta"])
    )
    return pressure, derivative


def _solve_density(t: float, p: float, liquid: bool) -> float:
    p_kpa = p / 1000.0
    ideal = p_kpa / (base.R * t)
    if p_kpa < 1e-15:
        return 0.0
    dc = RHO_CRIT_MOL_PER_L
    density = dc * 3.0 if liquid else ideal
    plog = math.log(p_kpa)
    vlog = -math.log(density)
    nfail = 0
    ifail = 0
    for it in range(1, 51):
        if vlog < -7.0 or vlog > 100.0 or it in (20, 30, 40) or ifail == 1:
            ifail = 0
            if nfail > 2:
                raise SolverNotConvergedError(50, p_kpa - 0.0, 1.0e-12)
            nfail += 1
            density = {1: dc * 3.0, 2: dc * 2.5, 3: dc * 2.0}.get(nfail, density)
            vlog = -math.log(density)
        density = math.exp(-vlog)
        p_calc, dpdd = _pressure_and_derivative_kpa(t, density)
        if dpdd < 1e-15 or p_calc < 1e-15:
            vinc = 0.1
            if density > dc:
                vinc = -0.1
            if it > 5:
                vinc /= 2.0
            if 10 < it < 20:
                vinc /= 5.0
            vlog += vinc
        else:
            dpdlv = -density * dpdd
            vdiff = (math.log(p_calc) - plog) * p_calc / dpdlv
            vlog -= vdiff
            if abs(vdiff) < 1e-12:
                if dpdd < 0.0:
                    ifail = 1
                else:
                    density = math.exp(-vlog)
                    if liquid:
                        rho = density * 1000.0
                        state = _state(t, rho)
                        if (
                            p_calc <= 0.0
                            or state["dp_dd"] <= 0.0
                            or state["cv"] <= 0.0
                            or state["cp"] <= 0.0
                            or state["sound"] <= 0.0
                        ):
                            raise SolverNotConvergedError(50, p_kpa - p_calc, 1.0e-12)
                    return density * 1000.0
    raise SolverNotConvergedError(50, p_kpa - 0.0, 1.0e-12)


def _state(t: float, rho: float) -> dict[str, float]:
    delta = rho / base.RHO_CRIT
    tau = base.T_CRIT / t
    id0, id_t, id_tt = base._ideal(delta, tau)
    res = base._residual(delta, tau)
    at = id_t + res["alpha_tau"]
    numer = 1.0 + delta * res["alpha_delta"] - delta * tau * res["alpha_delta_tau"]
    denom = 1.0 + 2.0 * delta * res["alpha_delta"] + delta * delta * res["alpha_delta_delta"]
    z = 1.0 + delta * res["alpha_delta"]
    u = base.R * t * tau * at
    h = base.R * t * (1.0 + delta * res["alpha_delta"] + tau * at)
    s = base.R * (tau * at - id0 - res["alpha"])
    cv = -base.R * tau * tau * (id_tt + res["alpha_tau_tau"])
    cp = cv + base.R * numer * numer / denom
    g = base.R * t * (1.0 + delta * res["alpha_delta"] + id0 + res["alpha"])
    dp_drho = base.R * t * denom
    dp_dt = base.R * rho * numer
    sound = math.sqrt(max(0.0, cp / cv * dp_drho / MOLAR_MASS))
    jt = (t / (rho * rho) * (dp_dt / dp_drho) - 1.0 / rho) / cp
    kappa = sound * sound * MOLAR_MASS / (base.R * t * z)
    phi = math.exp(res["alpha"] + delta * res["alpha_delta"] - math.log(z))
    return {
        "z": z,
        "u": u,
        "h": h,
        "s": s,
        "cv": cv,
        "cp": cp,
        "g": g,
        "sound": sound,
        "jt": jt,
        "kappa": kappa,
        "dp_dt": dp_dt,
        "dp_dd": dp_drho,
        "phi": phi,
    }


def vega_eos_phase(T: Q, P: Q, compressed_phase: str = "vapour") -> VegaEosPhaseResult:
    """The Vega helium phase state at the requested density root."""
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
    liquid = compressed_phase == "liquid"
    rho = _solve_density(t, p, liquid)
    if liquid and t < base.T_CRIT and rho / 1000.0 <= RHO_CRIT_MOL_PER_L:
        raise SolverNotConvergedError(50, math.nan, 1.0e-12)
    state = _state(t, rho)
    phase_z = state["z"] * base.R / NEQSIM_R

    return VegaEosPhaseResult(
        z_factor=phase_z,
        molar_density=from_si(rho, "mol/m**3"),
        molar_volume=from_si(1.0 / rho, "m**3/mol"),
        pressure=from_si(rho * base.R * t * state["z"], "Pa"),
        phase_type="liquid" if liquid else "gas",
        enthalpy=from_si(state["h"], "J/mol"),
        entropy=from_si(state["s"], "J/(mol*K)"),
        internal_energy=from_si(state["u"], "J/mol"),
        gibbs_energy=from_si(state["g"], "J/mol"),
        cp=from_si(state["cp"], "J/(mol*K)"),
        cv=from_si(state["cv"], "J/(mol*K)"),
        sound_speed=from_si(state["sound"], "m/s"),
        jt=from_si(state["jt"], "K/Pa"),
        kappa=state["kappa"],
        dp_dt=from_si(state["dp_dt"], "Pa/K"),
        dp_dd=from_si(state["dp_dd"], "J/mol"),
        fugacity_coefficient=state["phi"] * NEQSIM_R / base.R,
        warnings=tuple(warnings),
    )
