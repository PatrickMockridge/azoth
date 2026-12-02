"""``eos.bubble_temperature_no_der`` - NeqSim's derivative-free bubble temperature.

Spec: ``specs/models/eos/bubble_temperature_no_der.toml``

``BubblePointTemperatureNoDer`` updates the temperature by
``T += 0.1 * T * (1 - ytotal)`` rather than a Newton step and stops on the class's
asymmetric ``Math.abs(ytotal) - 1 > 1e-9`` test. Both are the class's own route;
``eos.bubble_temperature`` names the base class and runs a different iteration.
"""

from __future__ import annotations

import math
from typing import Any

from azoth import _models_gen
from azoth.core.errors import SolverNotConvergedError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BubbleTemperatureNoDerResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import (
    WILSON_CONSTANT,
    phase_state,
    reduced_parameters,
)
from azoth.eos.reference._phase_boundary import VAPOUR, _check_composition
from azoth.eos.reference._pure_saturation_temperature import pure_saturation_temperature
from azoth.eos.reference._saturation_variant import (
    evaluate,
    normalise_checked,
    wilson_k,
)

MODEL_ID = "eos.bubble_temperature_no_der"

INNER_TOLERANCE = 1.0e-4
INNER_MAX_ITERATIONS = 100
TEMPERATURE_TOLERANCE = 1.0e-8
SUPERCRITICAL_RESIDUAL = 1.0e-5
COLLAPSED_K = 1.0e-3
DEFAULT_START_TEMPERATURE = 300.0


def bubble_temperature_no_der(
    mixture: Mixture, P: Q, x: list[float]
) -> BubbleTemperatureNoDerResult:
    """The bubble-point temperature of a mixture."""
    spec = _models_gen.model(MODEL_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    pressure = input_to_si(spec, "P", P)
    apply_checks(checks.on_input, {"P": pressure}.get, warnings)
    algorithm = spec["algorithm"]
    n = len(mixture)

    if n == 1:
        temperature = pure_saturation_temperature(mixture, pressure, algorithm)
        reduced = reduced_parameters(mixture, temperature, pressure)
        kij = mixture.effective_kij(reduced.t_kelvin)
        liquid = phase_state(reduced, kij, [1.0], liquid=True)
        vapour = phase_state(reduced, kij, [1.0], liquid=False)
        min_t_over_tc = temperature / mixture.components[0].Tc.to_base_units().magnitude
        apply_checks(
            checks.derived,
            lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
            warnings,
        )
        return BubbleTemperatureNoDerResult(
            temperature=from_si(temperature, "K"),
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
    initial = algorithm.get("initial_temperature", DEFAULT_START_TEMPERATURE)
    answer = _solve(mixture, pressure, list(x), algorithm, initial)
    supercritical = abs(answer["ytotal"] - 1.0) >= SUPERCRITICAL_RESIDUAL or (
        answer["ktot"] < COLLAPSED_K and n > 1
    )
    if supercritical and answer["ktot"] < COLLAPSED_K:
        guess = _wilson_bubble_temperature(mixture, pressure, list(x))
        if guess is not None:
            answer = _solve(mixture, pressure, list(x), algorithm, guess)
            supercritical = abs(answer["ytotal"] - 1.0) >= SUPERCRITICAL_RESIDUAL or (
                answer["ktot"] < COLLAPSED_K and n > 1
            )

    min_t_over_tc = min(
        answer["temperature"] / c.Tc.to_base_units().magnitude for c in mixture.components
    )
    apply_checks(
        checks.derived,
        lambda name: min_t_over_tc if name == "min_t_over_tc" else None,
        warnings,
    )
    return BubbleTemperatureNoDerResult(
        temperature=from_si(answer["temperature"], "K"),
        incipient=tuple(answer["incipient"]),
        k=tuple(answer["k"]),
        z_liquid=answer["z_liquid"],
        z_vapour=answer["z_vapour"],
        min_t_over_tc=min_t_over_tc,
        supercritical=supercritical,
        iterations=answer["iterations"],
        residual=abs(answer["ytotal"] - 1.0),
        warnings=tuple(warnings),
    )


def _solve(
    mixture: Mixture,
    pressure: float,
    x: list[float],
    algorithm: dict[str, Any],
    initial_temperature: float,
) -> dict[str, Any]:
    tolerance = algorithm["tolerance"]
    n = len(mixture)
    temperature = initial_temperature
    other = normalise_checked(
        [xi * ki for xi, ki in zip(x, wilson_k(mixture, temperature, pressure), strict=True)],
        tolerance,
    )

    iterations = 0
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
            change = max(abs(a - b) for a, b in zip(raw, trial, strict=True))
            trial = normalise_checked(raw, tolerance)
            if change <= INNER_TOLERANCE:
                break
        other = trial
        ytotal = sum(raw)
        ktot = sum(abs(k - 1.0) for k in last_k)

        clamped = min(max(ytotal, 0.8), 1.2)
        old_temperature = temperature
        temperature += 0.1 * temperature * (1.0 - clamped)
        if not math.isfinite(temperature) or temperature <= 0.0:
            raise SolverNotConvergedError(iterations, abs(ytotal - 1.0), tolerance)
        residual_test = abs(ytotal) - 1.0 > tolerance
        step_test = abs(temperature - old_temperature) / old_temperature > TEMPERATURE_TOLERANCE
        if not ((residual_test or step_test) and iterations < algorithm["max_iterations"]):
            break

    incipient = normalise_checked(other, tolerance)
    k, liquid, vapour = evaluate(mixture, temperature, pressure, x, incipient, VAPOUR)
    return {
        "temperature": temperature,
        "incipient": incipient,
        "k": k,
        "z_liquid": liquid.z,
        "z_vapour": vapour.z,
        "ytotal": ytotal,
        "ktot": ktot,
        "iterations": iterations,
    }


def _wilson_bubble_temperature(mixture: Mixture, pressure: float, x: list[float]) -> float | None:
    """Wilson's bubble-point temperature estimate, used only for the one restart."""
    components = mixture.components
    lower = 0.2 * min(c.Tc.to_base_units().magnitude for c in components)
    upper = max(c.Tc.to_base_units().magnitude for c in components)

    def residual(t: float) -> float:
        total = 0.0
        for component, xi in zip(components, x, strict=True):
            pc = component.Pc.to_base_units().magnitude
            tc = component.Tc.to_base_units().magnitude
            k = pc / pressure * math.exp(WILSON_CONSTANT * (1.0 + component.omega) * (1.0 - tc / t))
            total += xi * k
        return total - 1.0

    lo = lower
    hi = upper
    f_lo = residual(lo)
    f_hi = residual(hi)
    if not math.isfinite(f_lo) or not math.isfinite(f_hi) or f_lo * f_hi > 0.0:
        return None
    for _ in range(100):
        mid = 0.5 * (lo + hi)
        f_mid = residual(mid)
        if f_mid == 0.0 or abs(hi - lo) / abs(mid) <= 1.0e-10:
            return mid
        if f_lo * f_mid <= 0.0:
            hi = mid
        else:
            lo = mid
            f_lo = f_mid
    return 0.5 * (lo + hi)


__all__ = ["bubble_temperature_no_der"]
