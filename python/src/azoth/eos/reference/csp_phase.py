"""``eos.csp_phase`` - the CSP-SRK phase over a methane BWRS reference.

Spec: ``specs/models/eos/csp_phase.toml``. The map is NeqSim's ``PhaseCSPsrkEos``:
``h_scale = b/bref``, ``f_scale = a bref/(a_ref b)``, ``T_ref = T/f_scale(T_ref)`` and
``V_ref = V/h_scale``. The mapped residual Helmholtz is the reference's at that state.
"""

from __future__ import annotations

import math
from collections.abc import Sequence
from typing import Any

from azoth.core.errors import InvalidInputError, OutOfRangeError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CspPhaseResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.components import bwrs_coefficients, mixture_of
from azoth.eos.reference._association import R
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference.bwrs_phase import (
    _be,
    _be_dt,
    _be_dt_dt,
    _bp,
    _bp_dt,
    _bp_dt_dt,
    _d2_helmholtz_drho2,
    _d2_helmholtz_dt2,
    _d2_helmholtz_dtdrho,
    _d_helmholtz_drho,
    _d_helmholtz_dt,
    _helmholtz,
    _mix,
)

MODEL_ID = "eos.csp_phase"
_PHASES = {"liquid": True, "vapour": False}
_TOLERANCE = 1e-10
_MAX_ITERATIONS = 100


def _spec() -> dict[str, Any]:
    from azoth import _models_gen

    return _models_gen.model(MODEL_ID)


def _positive(field: str, value: float) -> float:
    if math.isfinite(value) and value > 0.0:
        return value
    raise OutOfRangeError(
        field,
        value,
        "a CSP scale or reference state must be finite and positive; the class refuses "
        "a non-positive intermediate rather than continuing with a NaN",
    )


def _attraction(
    x: Sequence[float],
    a: Sequence[float],
    a_t: Sequence[float],
    a_tt: Sequence[float],
    kij: Sequence[Sequence[float]],
) -> tuple[float, float, float]:
    value = first = second = 0.0
    for i in range(len(x)):
        for j in range(len(x)):
            cross = math.sqrt(a[i] * a[j])
            if cross == 0.0:
                continue
            weight = x[i] * x[j] * (1.0 - kij[i][j])
            value += weight * cross
            numerator = a_t[i] * a[j] + a[i] * a_t[j]
            first += weight * 0.5 * numerator / cross
            second += weight * (
                0.5 * (a_tt[i] * a[j] + 2.0 * a_t[i] * a_t[j] + a[i] * a_tt[j]) / cross
                - 0.25 * numerator * numerator / (cross * cross * cross)
            )
    return value, first, second


def csp_phase(
    components: Sequence[str],
    T: Q,
    P: Q,
    x: Sequence[float],
    compressed_phase: str,
) -> CspPhaseResult:
    """One CSP-SRK phase's state.

    Args:
        components: the fluid's substances, by name.
        T: absolute temperature.
        P: absolute pressure.
        x: the phase's mole fractions, checked rather than renormalised.
        compressed_phase: ``"liquid"`` or ``"vapour"``, which root to choose.

    Raises:
        InvalidInputError: for an unknown name or ion, a composition of the wrong
            length or sum, or a root spelling the model does not have.
        OutOfRangeError: if ``T`` or ``P`` is not positive, or a scale or reference
            state is not finite and positive.
        SolverNotConvergedError: if the reference-temperature fixed point misses its
            tolerance.
    """
    spec = _spec()
    warnings: list[Warning] = []
    t = input_to_si(spec, "T", T)
    p = input_to_si(spec, "P", P)
    apply_checks(checks_for(spec).on_input, {"T": t, "P": p}.get, warnings)

    if compressed_phase not in _PHASES:
        raise InvalidInputError(
            "compressed_phase",
            f"is {compressed_phase!r}; the roots this model has are {sorted(_PHASES)}",
        )
    n = len(components)
    if len(x) != n:
        raise InvalidInputError(
            "x", f"a mixture of {n} components needs {n} mole fractions, but x has {len(x)}"
        )
    if any(value < 0.0 for value in x):
        raise InvalidInputError("x", "a mole fraction cannot be negative")
    total = sum(x)
    if abs(total - 1.0) > 1.0e-9:
        raise InvalidInputError(
            "x",
            f"the mole fractions sum to {total}, not to one. Renormalising them here would "
            "make a composition error invisible in every number downstream, so it is "
            "refused instead",
        )

    mixture, _ = mixture_of(list(components), eos="srk")
    reduced = reduced_parameters(mixture, t, p)
    warnings.extend(reduced.warnings)
    kij = mixture.effective_kij(t)
    state = phase_state(reduced, kij, list(x), liquid=_PHASES[compressed_phase])

    rt = R * t
    a = [value * rt * rt / p for value in reduced.a]
    a_t = [ai * psi / t for ai, psi in zip(a, reduced.psi, strict=True)]
    a_tt = [
        ai * (psi * psi + psi_t - psi) / (t * t)
        for ai, psi, psi_t in zip(a, reduced.psi, reduced.psi_t, strict=True)
    ]
    b = [value * rt / p for value in reduced.b]

    a_mix, a_mix_t, a_mix_tt = _attraction(x, a, a_t, a_tt, kij)
    b_mix = sum(xi * bi for xi, bi in zip(x, b, strict=True))
    _positive("a_mix", a_mix)
    _positive("b_mix", b_mix)

    coefficients = bwrs_coefficients("methane")
    methane_mixture, _ = mixture_of(["methane"], eos="srk")
    methane = methane_mixture.components[0]
    bref = (
        (2.0 ** (1.0 / 3.0) - 1.0)
        / 3.0
        * R
        * methane.Tc.to_base_units().magnitude
        / methane.Pc.to_base_units().magnitude
    )

    def reference(t_ref: float) -> tuple[float, float, float]:
        reduced_ref = reduced_parameters(methane_mixture, t_ref, p)
        a_ref = reduced_ref.a[0] * (R * t_ref) ** 2 / p
        psi = reduced_ref.psi[0]
        psi_t = reduced_ref.psi_t[0]
        return (
            a_ref,
            a_ref * psi / t_ref,
            a_ref * (psi * psi + psi_t - psi) / (t_ref * t_ref),
        )

    t_ref = t
    residual = math.inf
    for _ in range(_MAX_ITERATIONS):
        a_ref, _, _ = reference(t_ref)
        _positive("reference attraction", a_ref)
        f_scale = _positive("energy scale", a_mix * bref / (a_ref * b_mix))
        mapped = _positive("reference temperature", t / f_scale)
        residual = abs((mapped - t_ref) / t_ref)
        if residual <= _TOLERANCE:
            t_ref = mapped
            break
        t_ref = 0.5 * (t_ref + mapped)
    else:
        raise SolverNotConvergedError(_MAX_ITERATIONS, residual, _TOLERANCE)

    a_ref, a_ref_t, a_ref_tt = reference(t_ref)
    f_scale = _positive("energy scale", a_mix * bref / (a_ref * b_mix))
    h_scale = _positive("volume scale", b_mix / bref)

    v = _positive("molar volume", state.z * R * t / p)
    v_ref = _positive("reference molar volume", v / h_scale)
    rho = 1.0 / (1000.0 * v_ref)

    bs = _bp(t_ref, coefficients.a)
    es = _be(t_ref, coefficients.a)
    bt = _bp_dt(t_ref, coefficients.a)
    et = _be_dt(t_ref, coefficients.a)
    btt = _bp_dt_dt(t_ref, coefficients.a)
    ett = _be_dt_dt(t_ref, coefficients.a)
    mb, me, gamma = _mix([1.0], [bs], [es], [coefficients.rhoc])

    f_ref = _helmholtz(t_ref, rho, mb, me, gamma)
    f_r = _d_helmholtz_drho(t_ref, rho, mb, me, gamma)
    f_rr = _d2_helmholtz_drho2(t_ref, rho, mb, me, gamma)
    f_t_ref = _d_helmholtz_dt(t_ref, rho, mb, me, bt, et, gamma)
    f_tt_ref = _d2_helmholtz_dt2(t_ref, rho, mb, me, bt, et, btt, ett, gamma)
    f_tr_ref = _d2_helmholtz_dtdrho(t_ref, rho, mb, me, bt, et, gamma)

    # `rho = 1/(1000 V)` gives `drho/dV = -1000 rho^2`, so the second derivative
    # carries 1e6.
    f_v_ref = f_r * (-1000.0 * rho * rho)
    f_vv_ref = f_rr * 1.0e6 * rho**4 + 2.0 * f_r * 1.0e6 * rho**3
    f_vt_ref = f_tr_ref * (-1000.0 * rho * rho)

    reference_slope = 1.0 / t_ref - a_ref_t / a_ref
    reference_curvature = -1.0 / t_ref**2 - a_ref_tt / a_ref + (a_ref_t / a_ref) ** 2
    mixture_curvature = -1.0 / t**2 - a_mix_tt / a_mix + (a_mix_t / a_mix) ** 2
    t_ref_t = (1.0 / t - a_mix_t / a_mix) / reference_slope
    t_ref_tt = (mixture_curvature - reference_curvature * t_ref_t**2) / reference_slope

    f_v = f_v_ref / h_scale
    f_vv = f_vv_ref / h_scale**2
    f_t = f_t_ref * t_ref_t
    f_tt = f_tt_ref * t_ref_t**2 + f_t_ref * t_ref_tt
    f_vt = f_vt_ref * t_ref_t / h_scale

    z = state.z
    phi_rho = -v * f_v
    phi_rho_rho = 2.0 * v * f_v + v * v * f_vv
    phi_t = t * f_t
    phi_t_t = t * t * f_tt
    phi_rho_t = -v * t * f_vt
    denominator = _positive("heat-capacity denominator", 1.0 + 2.0 * phi_rho + phi_rho_rho)

    h_res = R * t * (z - 1.0 - phi_t)
    s_res = R * (math.log(z) - f_ref - phi_t)
    cv_res = -R * (2.0 * phi_t + phi_t_t)
    cp_res = cv_res + R * (z + phi_rho_t) ** 2 / denominator - R

    component_f_scale: list[float] = []
    component_h_scale: list[float] = []
    ln_phi: list[float] = []
    psi_ref = a_ref_t / a_ref * t_ref
    for i in range(len(x)):
        h_i = b[i] / bref
        row = sum(x[j] * (1.0 - kij[i][j]) * math.sqrt(a[i] * a[j]) for j in range(len(x)))
        term_l = 2.0 * row / a_mix
        f_i = (term_l - h_i / h_scale - psi_ref) / (1.0 - psi_ref) * f_scale
        ratio = 1.0 - f_i / f_scale
        term1 = f_i * f_ref / f_scale
        term2 = f_t_ref * ratio * t_ref + f_v_ref * (-h_i / h_scale * v_ref)
        # ``f_scale * T_ref/T`` is one, so the class's ``term3`` carries no ``T_ref``.
        term3 = f_ref * ratio
        ln_phi.append(term1 + term2 + term3 - math.log(z))
        component_f_scale.append(f_i)
        component_h_scale.append(h_i)

    return CspPhaseResult(
        z_factor=z,
        ln_phi=tuple(ln_phi),
        h_res=from_si(h_res, "J/mol"),
        s_res=from_si(s_res, "J/(mol*K)"),
        cp_res=from_si(cp_res, "J/(mol*K)"),
        molar_volume=from_si(v, "m**3/mol"),
        residual_helmholtz=f_ref,
        f_scale=f_scale,
        h_scale=h_scale,
        reference_temperature=from_si(t_ref, "K"),
        reference_pressure=from_si(p * h_scale / f_scale, "Pa"),
        reference_molar_volume=from_si(v_ref, "m**3/mol"),
        component_f_scale=tuple(component_f_scale),
        component_h_scale=tuple(component_h_scale),
        warnings=tuple(warnings),
    )
