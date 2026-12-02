"""The saturation pressure of a pure component on the feed's own cubic.

The mirror of :mod:`azoth.eos.reference._pure_saturation_temperature`: at a fixed
temperature the saturation pressure is the pressure at which the liquid and vapour
roots of *the feed's own cubic* have equal fugacity. ``eos.pure_saturation`` is a
Peng-Robinson scalar calculation, and the pressure-variant flashes need the feed's
cubic instead.
"""

from __future__ import annotations

import math
from typing import Any

from azoth.core.errors import InvalidInputError, OutOfRangeError, SolverNotConvergedError
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters


def pure_saturation_pressure(mixture: Mixture, t: float, algorithm: dict[str, Any]) -> float:
    """The pressure at which a pure component's two cubic roots have equal fugacity.

    ``t`` is in kelvin and the returned pressure in pascal. ``algorithm`` is the
    calling model's own spec algorithm, so its bracket, tolerance and cap are the
    spec's.
    """
    if len(mixture.components) != 1:
        raise InvalidInputError(
            "components",
            f"a pure component's saturation line needs one component and this mixture "
            f"has {len(mixture.components)}",
        )
    component = mixture.components[0]
    pc = float(component.Pc.to_base_units().magnitude)
    tc = float(component.Tc.to_base_units().magnitude)
    if t != t or t <= 0.0:
        raise OutOfRangeError("T", t, "a saturation pressure is asked at a positive temperature")
    if t >= tc:
        raise OutOfRangeError(
            "T",
            t,
            f"the critical temperature is {tc:.6e} K, so {t:.6e} K is above the saturation "
            f"line at every pressure and a pure component there has no two-phase state "
            f"to find - NeqSim's own guard is the same comparison",
        )
    bracket = algorithm.get("bracket")
    if bracket is None:
        raise InvalidInputError(
            "algorithm.bracket",
            f"scheme {algorithm.get('scheme')!r} scans a bracket but the spec declares none",
        )

    x = [1.0]

    def residual(p: float) -> float | None:
        try:
            reduced = reduced_parameters(mixture, t, p)
            kij = mixture.effective_kij(reduced.t_kelvin)
            liquid = phase_state(reduced, kij, list(x), liquid=True)
            vapour = phase_state(reduced, kij, list(x), liquid=False)
        except Exception:
            return None
        if abs(liquid.z - vapour.z) <= 1.0e-12 * max(abs(liquid.z), 1.0):
            return None
        return liquid.ln_phi[0] - vapour.ln_phi[0]

    lower = bracket["lower"] * pc
    upper = bracket["upper"] * pc
    steps = max(int(bracket["steps"]), 2)
    previous = None if (value := residual(lower)) is None else (lower, value)
    found: tuple[float, float] | None = None
    for step in range(1, steps + 1):
        p = lower + (upper - lower) * step / steps
        value = residual(p)
        current = None if value is None else (p, value)
        if (
            previous is not None
            and current is not None
            and previous[1] >= 0.0
            and current[1] <= 0.0
        ):
            found = (previous[0], current[0])
            break
        previous = current
    if found is None:
        raise SolverNotConvergedError(steps, math.nan, algorithm["tolerance"])

    lo, hi = found
    residual_at_mid = math.nan
    for iteration in range(algorithm["max_iterations"]):
        mid = 0.5 * (lo + hi)
        if (hi - lo) / abs(mid) <= algorithm["tolerance"]:
            return mid
        value = residual(mid)
        if value is None:
            hi = mid
        elif value > 0.0:
            residual_at_mid = value
            lo = mid
        else:
            residual_at_mid = value
            hi = mid
        if iteration + 1 == algorithm["max_iterations"]:
            break
    raise SolverNotConvergedError(
        algorithm["max_iterations"], residual_at_mid, algorithm["tolerance"]
    )
