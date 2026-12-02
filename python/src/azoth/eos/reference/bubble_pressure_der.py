"""``eos.bubble_pressure_der`` - NeqSim's derivative bubble-point pressure.

Spec: ``specs/models/eos/bubble_pressure_der.toml``

``BubblePointPressureFlashDer`` Newtons the pressure with
``deriv = sum x K (dln phi_liq/dP - dln phi_vap/dP)``. Its restart guards call
``run()`` recursively with no bound, so a state that would recurse forever here is a
``SolverNotConverged`` after a counted number of restarts. The class's supercritical
flag is an output, not a refusal.
"""

from __future__ import annotations

import math

from azoth import _models_gen
from azoth.core.errors import InvalidInputError, SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BubblePressureDerResult
from azoth.core.units import Q, from_si, input_to_si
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

MODEL_ID = "eos.bubble_pressure_der"

INNER_TOLERANCE = 1.0e-8
INNER_MAX_ITERATIONS = 100
PRESSURE_TOLERANCE = 1.0e-6
RESIDUAL_TOLERANCE = 1.0e-7
SUPERCRITICAL_RESIDUAL = 1.0e-4
COLLAPSED_K = 1.0e-3
MAX_RESTARTS = 20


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

    other = normalise_checked(
        [xi * ki for xi, ki in zip(x, wilson_k(mixture, temperature, pressure), strict=True)],
        tolerance,
    )
    iterations = 0
    restarts = 0
    ytotal = 1.0
    ktot = 0.0
    last_k = [0.0] * n
    while True:
        iterations += 1
        if iterations > algorithm["max_iterations"]:
            break
        trial = normalise_checked(other, tolerance)
        raw = trial
        for _ in range(INNER_MAX_ITERATIONS):
            last_k, _, _ = evaluate(mixture, temperature, pressure, x, trial, VAPOUR)
            raw = [xi * ki for xi, ki in zip(x, last_k, strict=True)]
            change = max(
                abs((a - b) / b) if b != 0.0 else abs(a - b)
                for a, b in zip(raw, trial, strict=True)
            )
            trial = normalise_checked(raw, tolerance)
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
            raise SolverNotConvergedError(iterations, abs(ytotal - 1.0), tolerance)

        old_pressure = pressure
        pressure -= (ytotal - 1.0) / deriv
        if not math.isfinite(pressure):
            raise SolverNotConvergedError(iterations, abs(ytotal - 1.0), tolerance)
        if pressure <= 0.0 or pressure > 5.0 * old_pressure:
            restarts += 1
            if restarts > MAX_RESTARTS:
                raise SolverNotConvergedError(iterations, abs(ytotal - 1.0), tolerance)
            pressure = old_pressure / 2.0 if pressure <= 0.0 else old_pressure * 5.0
            other = normalise_checked(
                [
                    xi * ki
                    for xi, ki in zip(x, wilson_k(mixture, temperature, pressure), strict=True)
                ],
                tolerance,
            )
            continue

        clamped = min(max(ytotal, 0.5), 1.5)
        residual_test = abs(clamped - 1.0) > RESIDUAL_TOLERANCE
        step_test = abs(old_pressure - pressure) / old_pressure > PRESSURE_TOLERANCE
        if not (
            ((residual_test or step_test) and iterations < algorithm["max_iterations"])
            or iterations < 5
        ):
            break

    result_incipient = normalise_checked(other, tolerance)
    k, liquid, vapour = evaluate(mixture, temperature, pressure, x, result_incipient, VAPOUR)
    min_t_over_tc = min(temperature / c.Tc.to_base_units().magnitude for c in mixture.components)
    apply_checks(
        checks.derived,
        lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
        warnings,
    )
    clamped = min(max(ytotal, 0.5), 1.5)
    supercritical = abs(clamped - 1.0) > SUPERCRITICAL_RESIDUAL or (ktot < COLLAPSED_K and n > 1)
    return BubblePressureDerResult(
        pressure=from_si(pressure, "Pa"),
        incipient=tuple(result_incipient),
        k=tuple(k),
        z_liquid=liquid.z,
        z_vapour=vapour.z,
        min_t_over_tc=min_t_over_tc,
        supercritical=supercritical,
        iterations=iterations,
        residual=abs(ytotal - 1.0),
        warnings=tuple(warnings),
    )


__all__ = ["bubble_pressure_der"]
