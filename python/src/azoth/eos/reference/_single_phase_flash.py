"""The damped temperature inversion shared by the GERG-2008 and Leachman PH/PS flashes.

The four NeqSim wrappers share one procedure: the phase surface's molar enthalpy or
entropy at a trial temperature is compared with a target, and the temperature is stepped
by a damped Newton with a ten-kelvin clamp. The PH wrapper works in ``1/T`` with a
relative residual; the PS wrapper works in ``T`` with an absolute one. The loop is the
class's, including the lagged error and the first-step damping overwrite.
"""

from __future__ import annotations

import math
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from typing import Any

from azoth.core.errors import InvalidInputError, SolverNotConvergedError


@dataclass(frozen=True, slots=True)
class Surface:
    """The single-phase surface at a trial temperature, in NeqSim's molar units."""

    h: float
    s: float
    cp: float
    z: float


@dataclass(frozen=True, slots=True)
class Solution:
    """The inversion's answer."""

    temperature: float
    iterations: int
    residual: float
    surface: Surface


def _algorithm(algorithm: Mapping[str, Any]) -> tuple[float, int, float]:
    return (
        float(algorithm["tolerance"]),
        int(algorithm["max_iterations"]),
        float(algorithm.get("initial_temperature", 300.0)),
    )


def solve_enthalpy(
    surface: Callable[[float], Surface],
    target: float,
    algorithm: Mapping[str, Any],
) -> Solution:
    """Invert the enthalpy for temperature, by ``PHflash*.solveQ``."""
    if target == 0.0:
        raise InvalidInputError("H", "the relative residual divides by |H|; zero has no scale")
    tolerance, max_iterations, start = _algorithm(algorithm)

    temperature = start
    reciprocal = 1.0 / start
    iterations = 1
    error = 1.0
    error_old = 1.0e10
    factor = 0.8
    correct = True

    while True:
        if abs(error) > abs(error_old) and factor > 0.1 and correct:
            factor *= 0.5
        elif abs(error) < abs(error_old) and correct:
            factor = iterations / (iterations + 1.0)
        iterations += 1
        old = reciprocal
        state = surface(temperature)
        q = (state.h - target) / abs(target)
        derivative = -temperature * temperature * state.cp / abs(target)
        new = old - factor * q / derivative
        if abs(temperature - 1.0 / new) > 10.0:
            new = 1.0 / (temperature - math.copysign(1.0, temperature - 1.0 / new) * 10.0)
            correct = False
        elif new < 0.0:
            new = abs(1.0 / (temperature + 10.0))
            correct = False
        elif math.isnan(new):
            new = old + 0.1
            correct = False
        else:
            correct = True
        reciprocal = new
        temperature = 1.0 / new
        error_old = error
        error = q
        if not (
            (abs(error) + abs(error_old) > tolerance or iterations < 3)
            and iterations < max_iterations
        ):
            break

    if abs(error) + abs(error_old) > tolerance:
        raise SolverNotConvergedError(iterations, abs(error), tolerance)
    final_state = surface(temperature)
    return Solution(
        temperature=temperature,
        iterations=iterations,
        residual=(final_state.h - target) / abs(target),
        surface=final_state,
    )


def solve_entropy(
    surface: Callable[[float], Surface],
    target: float,
    algorithm: Mapping[str, Any],
) -> Solution:
    """Invert the entropy for temperature, by ``PSFlash*.solveQ``."""
    tolerance, max_iterations, start = _algorithm(algorithm)

    temperature = start
    iterations = 1
    error = 1.0
    error_old = 1.0e11
    factor = 0.8
    correct = True

    while True:
        if error > error_old and factor > 0.1 and correct:
            factor *= 0.5
        elif error < error_old and correct:
            factor = 1.0
        iterations += 1
        old = temperature
        state = surface(temperature)
        q = target - state.s
        derivative = -state.cp / temperature
        new = old - factor * q / derivative
        if abs(temperature - new) > 10.0:
            new = temperature - math.copysign(1.0, temperature - new) * 10.0
            correct = False
        elif new < 0.0:
            new = abs(temperature - 10.0)
            correct = False
        elif math.isnan(new):
            new = old + 1.0
            correct = False
        else:
            correct = True
        temperature = new
        error_old = error
        error = abs(q)
        if not ((error + error_old > tolerance or iterations < 3) and iterations < max_iterations):
            break

    if error + error_old > tolerance:
        raise SolverNotConvergedError(iterations, error, tolerance)
    final_state = surface(temperature)
    return Solution(
        temperature=temperature,
        iterations=iterations,
        residual=target - final_state.s,
        surface=final_state,
    )
