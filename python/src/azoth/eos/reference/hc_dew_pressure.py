"""``eos.hc_dew_pressure`` - NeqSim's ``HCdewPointPressureFlash``.

Spec: ``specs/models/eos/hc_dew_pressure.toml``

The class's damped fixed point, its Wilson retry and its restore. It is **not**
``eos.dew_pressure``: that id is the Newton on ``ln P`` in ``_phase_boundary``.
"""

from __future__ import annotations

import math
from typing import NamedTuple

from azoth import _models_gen
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HcDewPressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.cubic import PR, SRK
from azoth.eos.mixture import Component, Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference._pure_saturation_pressure import pure_saturation_pressure
from azoth.eos.reference.pt_flash import check_composition

MODEL_ID = "eos.hc_dew_pressure"

MAX_ITERATIONS = 5000
TRACE_MOLE_FRACTION = 1.0e-20
WILSON_COEFFICIENT = 5.373


class DewRun(NamedTuple):
    """One `DewPointPressureFlash` run's state."""

    pressure: float
    liquid: tuple[float, ...]
    vapour: tuple[float, ...]
    k: tuple[float, ...]
    supercritical: bool


def _wilson_k(component: Component, t: float, pressure: float) -> float:
    tc = float(component.Tc.to_base_units().magnitude)
    pc = float(component.Pc.to_base_units().magnitude)
    return pc / pressure * math.exp(WILSON_COEFFICIENT * (1.0 + component.omega) * (1.0 - tc / t))


def _normalise(values: list[float]) -> list[float] | None:
    total = sum(values)
    if total > 0.0 and math.isfinite(total):
        return [value / total for value in values]
    return None


def _dew_run(mixture: Mixture, t: float, z: list[float], start: float) -> DewRun:
    """``DewPointPressureFlash.run``'s damped fixed point from ``start``."""
    n = len(z)
    cubic = mixture.cubic in (PR, SRK)
    pressure = start
    k = [_wilson_k(component, t, start) for component in mixture.components]
    liquid_raw = [z[i] / k[i] for i in range(n)]
    xtotal = sum(liquid_raw)
    previous_k = list(k)
    composition_change = math.nan
    ktot = math.nan
    converged = False

    for _ in range(MAX_ITERATIONS):
        if xtotal <= 0.0 or not math.isfinite(xtotal):
            return _supercritical(pressure, liquid_raw, z, k)
        liquid = _normalise(liquid_raw)
        if liquid is None:
            return _supercritical(pressure, liquid_raw, z, k)
        reduced = reduced_parameters(mixture, t, pressure)
        kij = mixture.effective_kij(reduced.t_kelvin)
        liquid_state = phase_state(reduced, kij, liquid, liquid=True)
        vapour_state = phase_state(reduced, kij, z, liquid=False)

        old_pressure = pressure
        ktot = 0.0
        xtotal = 0.0
        composition_change = 0.0
        for i in range(n):
            new_k = math.exp(liquid_state.ln_phi[i] - vapour_state.ln_phi[i])
            if z[i] > 0.0:
                change = abs(new_k / previous_k[i] - 1.0)
                if change > composition_change:
                    composition_change = change
            k[i] = new_k
            liquid_raw[i] = z[i] / new_k
            xtotal += liquid_raw[i]
            ktot += abs(new_k - 1.0)
        previous_k = list(k)
        if not math.isfinite(xtotal) or xtotal <= 0.0:
            return _supercritical(pressure, liquid_raw, z, k)
        damping = 1.0 if cubic and abs(xtotal - 1.0) < 0.1 and composition_change < 0.1 else 0.1
        pressure = old_pressure + damping * (old_pressure / xtotal - old_pressure)
        if not math.isfinite(pressure) or pressure <= 0.0:
            return _supercritical(old_pressure, liquid_raw, z, k)
        if (
            abs(xtotal - 1.0) <= 1.0e-10
            and abs(old_pressure - pressure) / old_pressure <= 1.0e-9
            and composition_change <= 1.0e-8
        ):
            converged = True
            break

    supercritical = (
        not converged
        or abs(xtotal - 1.0) >= 1.0e-8
        or composition_change > 1.0e-7
        or math.isnan(composition_change)
        or not math.isfinite(ktot)
        or (ktot < 1.0e-3 and n > 1)
    )
    liquid = _normalise(liquid_raw) or list(z)
    return DewRun(
        pressure=pressure,
        liquid=tuple(liquid),
        vapour=tuple(z),
        k=tuple(k),
        supercritical=supercritical,
    )


def _supercritical(
    pressure: float, liquid_raw: list[float], z: list[float], k: list[float]
) -> DewRun:
    return DewRun(
        pressure=pressure,
        liquid=tuple(_normalise(liquid_raw) or list(z)),
        vapour=tuple(z),
        k=tuple(k),
        supercritical=True,
    )


def _wilson_dew_pressure(mixture: Mixture, t: float, z: list[float], pressure: float) -> float:
    total = 0.0
    for i, component in enumerate(mixture.components):
        if z[i] <= TRACE_MOLE_FRACTION:
            continue
        total += z[i] / _wilson_k(component, t, pressure)
    if total > 0.0 and math.isfinite(total):
        return pressure / total
    return math.nan


def hc_dew_pressure(
    mixture: Mixture,
    T: Q,
    z: list[float],
    initial_pressure: Q,
) -> HcDewPressureResult:
    """The HC dew pressure of a mixture at a temperature.

    Raises:
        OutOfRangeError: for a pure component at or above its critical temperature, and
            for a non-positive ``T`` or ``initial_pressure``.
        InvalidInputError: if ``z`` is not a composition.
    """
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    n = len(mixture.components)
    check_composition(list(z), n, "z")
    t_si = input_to_si(spec, "T", T)
    p_si = input_to_si(spec, "initial_pressure", initial_pressure)
    apply_checks(checks.on_input, {"T": t_si, "initial_pressure": p_si}.get, warnings)

    if n == 1:
        tc = mixture.components[0].Tc.to_base_units().magnitude
        if t_si >= tc:
            raise OutOfRangeError(
                "T",
                t_si,
                "No pure-component saturation pressure exists at or above the critical temperature",
            )
        pure_spec = _models_gen.model("eos.pure_saturation")
        p_sat = pure_saturation_pressure(mixture, t_si, pure_spec["algorithm"])
        return HcDewPressureResult(
            pressure=from_si(p_sat, "Pa"),
            liquid_composition=(1.0,),
            vapour_composition=(1.0,),
            k=(1.0,),
            supercritical=False,
            warnings=tuple(warnings),
        )

    first = _dew_run(mixture, t_si, list(z), p_si)
    state = first
    if first.supercritical:
        estimate = _wilson_dew_pressure(mixture, t_si, list(z), first.pressure)
        if math.isfinite(estimate) and estimate > 0.0:
            state = _dew_run(mixture, t_si, list(z), estimate)

    if state.supercritical:
        k = tuple(_wilson_k(component, t_si, p_si) for component in mixture.components)
        return HcDewPressureResult(
            pressure=from_si(p_si, "Pa"),
            liquid_composition=tuple(z),
            vapour_composition=tuple(z),
            k=k,
            supercritical=True,
            warnings=tuple(warnings),
        )
    return HcDewPressureResult(
        pressure=from_si(state.pressure, "Pa"),
        liquid_composition=state.liquid,
        vapour_composition=state.vapour,
        k=state.k,
        supercritical=False,
        warnings=tuple(warnings),
    )
