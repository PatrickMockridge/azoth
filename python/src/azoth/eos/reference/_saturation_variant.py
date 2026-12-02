"""The shared arithmetic of the saturation-variant flashes.

``BubblePointPressureFlashDer``, ``BubblePointTemperatureNoDer`` and
``DewPointTemperatureFlashDer`` each run a K-value loop inside an outer state update.
The loops' stopping rules and clamps are the classes' own and live in their modules;
what is here is the phase-state evaluation, the K-values, the composition
normalisation and the Wilson seed, written once.
"""

from __future__ import annotations

import math

from azoth.core.errors import SolverNotConvergedError
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import (
    PhaseDerivatives,
    PhaseState,
    phase_derivatives,
    phase_state,
    reduced_parameters,
    wilson_saturation_pressures,
)
from azoth.eos.reference._phase_boundary import VAPOUR


def evaluate(
    mixture: Mixture,
    temperature: float,
    pressure: float,
    held: list[float],
    other: list[float],
    incipient: str,
) -> tuple[list[float], PhaseState, PhaseState]:
    """Evaluate both phases at a state and return their K-values."""
    reduced = reduced_parameters(mixture, temperature, pressure)
    kij = mixture.effective_kij(reduced.t_kelvin)
    if incipient == VAPOUR:
        liquid_x, vapour_x = held, other
    else:
        liquid_x, vapour_x = other, held
    liquid = phase_state(reduced, kij, list(liquid_x), liquid=True)
    vapour = phase_state(reduced, kij, list(vapour_x), liquid=False)
    k = [math.exp(liq - vap) for liq, vap in zip(liquid.ln_phi, vapour.ln_phi, strict=True)]
    return k, liquid, vapour


def pair_derivatives(
    mixture: Mixture,
    temperature: float,
    pressure: float,
    held: list[float],
    other: list[float],
    incipient: str,
) -> tuple[PhaseDerivatives, PhaseDerivatives]:
    """The two phases' ``ln phi`` derivatives at a state."""
    reduced = reduced_parameters(mixture, temperature, pressure)
    kij = mixture.effective_kij(reduced.t_kelvin)
    if incipient == VAPOUR:
        liquid_x, vapour_x = held, other
    else:
        liquid_x, vapour_x = other, held
    liquid = phase_state(reduced, kij, list(liquid_x), liquid=True)
    vapour = phase_state(reduced, kij, list(vapour_x), liquid=False)
    return (
        phase_derivatives(
            reduced,
            kij,
            list(liquid_x),
            liquid.z,
            temperature=temperature,
            pressure=pressure,
        ),
        phase_derivatives(
            reduced,
            kij,
            list(vapour_x),
            vapour.z,
            temperature=temperature,
            pressure=pressure,
        ),
    )


def normalise_checked(values: list[float], tolerance: float) -> list[float]:
    """Normalise a composition, refusing one with no positive sum."""
    total = sum(values)
    if not math.isfinite(total) or total <= 0.0:
        raise SolverNotConvergedError(0, total, tolerance)
    return [value / total for value in values]


def wilson_k(mixture: Mixture, temperature: float, pressure: float) -> list[float]:
    """Wilson's K-value estimate, ``psat_i(T) / P``."""
    return [
        psat / pressure for psat in wilson_saturation_pressures(mixture.components, temperature)
    ]
