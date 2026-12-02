"""The saturation temperature of a pure component on the feed's own cubic.

``azoth.eos.reference.pure_saturation`` is Peng-Robinson only, and the bubble/dew
temperature models refuse a one-component mixture. The pure-component flash models need
neither restriction: at a fixed pressure the saturation temperature is the temperature at
which the liquid and vapour roots of *the feed's own cubic* have equal fugacity. This
helper solves that residual - ``ln phi_liquid - ln phi_vapour`` - by scanning the reduced
temperature bracket for a sign change and bisecting it.
"""

from __future__ import annotations

from typing import Any

from azoth.core.errors import InvalidInputError, OutOfRangeError, SolverNotConvergedError
from azoth.eos.mixture import Mixture
from azoth.eos.reference._mixture_state import phase_state, reduced_parameters


def pure_saturation_temperature(mixture: Mixture, p: float, algorithm: dict[str, Any]) -> float:
    """The temperature at which a pure component's two cubic roots have equal fugacity.

    ``p`` is in pascals and the returned temperature in kelvin. ``algorithm`` is the
    calling model's own spec algorithm, so the bracket, tolerance and cap are the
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
    if p != p or p <= 0.0:
        raise OutOfRangeError("P", p, "a saturation temperature is asked at a positive pressure")
    if p >= pc:
        raise OutOfRangeError(
            "P",
            p,
            f"the critical pressure is {pc:.6e} Pa, so {p:.6e} Pa is above the saturation "
            f"line at every temperature and a pure component there has no two-phase state "
            f"to find - NeqSim's own guard is the same comparison",
        )
    bracket = algorithm.get("bracket")
    if bracket is None:
        raise InvalidInputError(
            "algorithm.bracket",
            f"scheme {algorithm.get('scheme')!r} scans a bracket but the spec declares none",
        )

    x = [1.0]

    def residual(t: float) -> float | None:
        try:
            reduced = reduced_parameters(mixture, t, p)
            liquid = phase_state(reduced, mixture.effective_kij(reduced.t_kelvin), x, liquid=True)
            vapour = phase_state(reduced, mixture.effective_kij(reduced.t_kelvin), x, liquid=False)
        except (InvalidInputError, OutOfRangeError, SolverNotConvergedError):
            return None
        if abs(liquid.z - vapour.z) <= 1.0e-12 * max(abs(liquid.z), 1.0):
            return None
        return liquid.ln_phi[0] - vapour.ln_phi[0]

    lower = float(bracket["lower"]) * tc
    upper = float(bracket["upper"]) * tc
    steps = max(int(bracket["steps"]), 2)
    value = residual(lower)
    previous = (lower, value) if value is not None else None
    found: tuple[float, float] | None = None
    for step in range(1, steps + 1):
        t = lower + (upper - lower) * step / steps
        value = residual(t)
        current = (t, value) if value is not None else None
        if previous is not None and current is not None:
            t0, r0 = previous
            t1, r1 = current
            if r0 <= 0.0 <= r1:
                found = (t0, t1)
                break
        previous = current
    if found is None:
        raise SolverNotConvergedError(steps, float("nan"), float(algorithm["tolerance"]))

    lo, hi = found
    tolerance = float(algorithm["tolerance"])
    residual_at_mid = float("nan")
    for _ in range(int(algorithm["max_iterations"])):
        mid = 0.5 * (lo + hi)
        if (hi - lo) / max(abs(mid), 1.0) <= tolerance:
            return mid
        value = residual(mid)
        if value is None:
            hi = mid
        elif value < 0.0:
            residual_at_mid = value
            lo = mid
        else:
            residual_at_mid = value
            hi = mid
    raise SolverNotConvergedError(int(algorithm["max_iterations"]), residual_at_mid, tolerance)
