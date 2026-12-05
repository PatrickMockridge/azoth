"""``eos.bubble_pressure_der`` - NeqSim's derivative bubble-point pressure.

Spec: ``specs/models/eos/bubble_pressure_der.toml``

``BubblePointPressureFlashDer`` Newtons the pressure with
``deriv = sum x K (dln phi_liq/dP - dln phi_vap/dP)``. When that fails - a non-finite
or non-positive step, a step past five times the old pressure, or a final residual
that misses - the class calls its ``runBaseFlash``, which runs
``BubblePointPressureFlash`` and takes that result's supercritical flag. The recursive
guards this port used to model were replaced upstream by that fallback (PR #5474,
closing #5468) at the pin.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BubblePressureDerResult
from azoth.core.units import Q, from_si, input_to_si, quantity
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters
from azoth.eos.reference._phase_boundary import VAPOUR, _check_composition
from azoth.eos.reference._pure_saturation_pressure import pure_saturation_pressure
from azoth.eos.reference._saturation_variant import (
    evaluate,
    normalise_checked,
    pair_derivatives,
    wilson_k,
)
from azoth.eos.reference.bubble_pressure import bubble_pressure

MODEL_ID = "eos.bubble_pressure_der"

INNER_TOLERANCE = 1.0e-8
INNER_MAX_ITERATIONS = 100
PRESSURE_TOLERANCE = 1.0e-6
RESIDUAL_TOLERANCE = 1.0e-7
#: ``BubblePointPressureFlash``'s final residual test, which sets its supercritical flag.
BASE_RESIDUAL_TOLERANCE = 1.0e-4
COLLAPSED_K = 1.0e-3


def _try_normalise(values: list[float], tolerance: float) -> list[float] | None:
    """A composition, or ``None`` where the checked form would raise."""
    try:
        return normalise_checked(values, tolerance)
    except SolverNotConvergedError:
        return None


def _base_flash(
    mixture: Mixture,
    temperature: float,
    x: list[float],
    warnings: list[Warning],
) -> BubblePressureDerResult:
    """``runBaseFlash``: run ``BubblePointPressureFlash`` and take its state.

    The Java resets the system to the caller's start pressure first; this port's base
    model brackets its own pressure, and the probe returns the same answer from a 1-bar
    and a 50-bar start, so the start is not carried. The base class has no supercritical
    output in this tree, so the flag is derived from the tests it sets it by: an invalid
    pressure, a final residual above ``1e-4``, or a collapsed K with more than one
    component. The unmodelled ``compositionChange`` arm is stated in the spec.
    """
    base = bubble_pressure(mixture, quantity(temperature, "K"), x)
    ktot = sum(abs(k - 1.0) for k in base.k)
    pressure = base.pressure.to("Pa").magnitude
    supercritical = (
        not math.isfinite(pressure)
        or pressure <= 0.0
        or base.residual > BASE_RESIDUAL_TOLERANCE
        or (ktot < COLLAPSED_K and len(base.k) > 1)
    )
    seen = {warning.code for warning in warnings}
    for warning in base.warnings:
        if warning.code not in seen:
            warnings.append(warning)
            seen.add(warning.code)
    return BubblePressureDerResult(
        pressure=base.pressure,
        incipient=base.incipient,
        k=base.k,
        z_liquid=base.z_liquid,
        z_vapour=base.z_vapour,
        min_t_over_tc=base.min_t_over_tc,
        supercritical=supercritical,
        iterations=base.iterations,
        residual=base.residual,
        warnings=tuple(warnings),
    )


def bubble_pressure_der(
    mixture: Mixture, T: Q, x: list[float], initial_pressure: Q
) -> BubblePressureDerResult:
    """The bubble-point pressure of a mixture."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    temperature = input_to_si(spec, "T", T)
    pressure = input_to_si(spec, "initial_pressure", initial_pressure)
    apply_checks(
        checks.on_input,
        {"T": temperature, "initial_pressure": pressure}.get,
        warnings,
    )
    algorithm = spec["algorithm"]
    tolerance = algorithm["tolerance"]
    n = len(mixture)

    if n == 1:
        p_sat = pure_saturation_pressure(mixture, temperature, algorithm)
        reduced = reduced_parameters(mixture, temperature, p_sat)
        kij = mixture.effective_kij(reduced.t_kelvin)
        liquid = phase_state(reduced, kij, [1.0], liquid=True)
        vapour = phase_state(reduced, kij, [1.0], liquid=False)
        min_t_over_tc = temperature / mixture.components[0].Tc.to_base_units().magnitude
        apply_checks(
            checks.derived,
            lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
            warnings,
        )
        return BubblePressureDerResult(
            pressure=from_si(p_sat, "Pa"),
            incipient=(1.0,),
            k=(1.0,),
            z_liquid=liquid.z,
            z_vapour=vapour.z,
            min_t_over_tc=min_t_over_tc,
            supercritical=False,
            iterations=0,
            residual=0.0,
            warnings=tuple(warnings),
        )

    _check_composition(list(x), n, "x")
    if not math.isfinite(pressure) or pressure <= 0.0:
        raise InvalidInputError(
            "initial_pressure",
            "the bubble-pressure Newton starts from the system's pressure, and "
            f"{pressure} Pa is not a state",
        )

    other = _try_normalise(
        [xi * ki for xi, ki in zip(x, wilson_k(mixture, temperature, pressure), strict=True)],
        tolerance,
    )
    if other is None:
        return _base_flash(mixture, temperature, x, warnings)
    iterations = 0
    ytotal = 1.0
    ktot = 0.0
    last_k = [0.0] * n
    while True:
        iterations += 1
        if iterations > algorithm["max_iterations"]:
            break
        trial = _try_normalise(other, tolerance)
        if trial is None:
            return _base_flash(mixture, temperature, x, warnings)
        raw = trial
        for _ in range(INNER_MAX_ITERATIONS):
            last_k, _, _ = evaluate(mixture, temperature, pressure, x, trial, VAPOUR)
            raw = [xi * ki for xi, ki in zip(x, last_k, strict=True)]
            change = max(
                abs((a - b) / b) if b != 0.0 else abs(a - b)
                for a, b in zip(raw, trial, strict=True)
            )
            trial = _try_normalise(raw, tolerance)
            if trial is None:
                return _base_flash(mixture, temperature, x, warnings)
            if change <= INNER_TOLERANCE:
                break
        other = trial
        ytotal = sum(raw)
        ktot = sum(abs(k - 1.0) for k in last_k)

        liquid_der, vapour_der = pair_derivatives(mixture, temperature, pressure, x, other, VAPOUR)
        deriv = sum(
            xi * ki * (liq - vap)
            for xi, ki, liq, vap in zip(
                x,
                last_k,
                liquid_der.d_ln_phi_dp,
                vapour_der.d_ln_phi_dp,
                strict=True,
            )
        )
        if not math.isfinite(deriv) or deriv == 0.0:
            return _base_flash(mixture, temperature, x, warnings)

        old_pressure = pressure
        pressure -= (ytotal - 1.0) / deriv
        # The class's guard: a non-finite, non-positive or five-times step is the
        # fallback to ``BubblePointPressureFlash``, not a restart.
        if not math.isfinite(pressure) or pressure <= 0.0 or pressure > 5.0 * old_pressure:
            return _base_flash(mixture, temperature, x, warnings)

        clamped = min(max(ytotal, 0.5), 1.5)
        residual_test = abs(clamped - 1.0) > RESIDUAL_TOLERANCE
        step_test = abs(old_pressure - pressure) / old_pressure > PRESSURE_TOLERANCE
        if not (
            ((residual_test or step_test) and iterations < algorithm["max_iterations"])
            or iterations < 5
        ):
            break

    result_incipient = _try_normalise(other, tolerance)
    if result_incipient is None:
        return _base_flash(mixture, temperature, x, warnings)
    k, liquid, vapour = evaluate(mixture, temperature, pressure, x, result_incipient, VAPOUR)
    min_t_over_tc = min(temperature / c.Tc.to_base_units().magnitude for c in mixture.components)
    apply_checks(
        checks.derived,
        lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
        warnings,
    )
    # The class's final tests: a residual that misses, a non-finite vapour sum or a
    # collapsed K cancels the derivative answer and runs the base flash.
    if (
        not math.isfinite(ytotal)
        or abs(ytotal - 1.0) > RESIDUAL_TOLERANCE
        or (ktot < COLLAPSED_K and n > 1)
    ):
        return _base_flash(mixture, temperature, x, warnings)
    return BubblePressureDerResult(
        pressure=from_si(pressure, "Pa"),
        incipient=tuple(result_incipient),
        k=tuple(k),
        z_liquid=liquid.z,
        z_vapour=vapour.z,
        min_t_over_tc=min_t_over_tc,
        # The derivative route leaves the class's flag false; a flagged state comes
        # from the base flash this function falls back to.
        supercritical=False,
        iterations=iterations,
        residual=abs(ytotal - 1.0),
        warnings=tuple(warnings),
    )


__all__ = ["bubble_pressure_der"]
