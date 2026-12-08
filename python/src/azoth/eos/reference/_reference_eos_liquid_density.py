"""The safeguarded high-density root finder of NeqSim's ``ReferenceEosLiquidDensitySolver``.

A reference equation of state has one dilute and one dense root below its critical
temperature, and Newton from an ideal-gas guess reaches the dilute one. This scans
downward from a density ceiling, brackets the first positive-slope pressure crossing,
and refines it with a Chebyshev proxy and a Newton correction where a slope is available,
or with bisection where it is not. It returns ``None`` when no such root is bracketed.
The density is in mol/L and the pressure in kPa.
"""

from __future__ import annotations

from collections.abc import Callable

from azoth.core.numerics import divide, square_root

MIN_DENSITY = 0.02
MAX_DENSITY = 60.0
SEARCH_FACTOR = 0.9
MAX_SEARCH_ITERATIONS = 80
MAX_BISECTION_ITERATIONS = 60
CHEBYSHEV_NODE_OFFSET = square_root(0.5)


def solve(target: float, pressure: Callable[[float], float]) -> float:
    """Find the highest mechanically stable density root at ``target``, without a slope."""
    return solve_in(target, pressure, None, MIN_DENSITY, MAX_DENSITY)


def solve_with_slope(
    target: float,
    pressure: Callable[[float], float],
    slope: Callable[[], float],
) -> float:
    """Find the highest mechanically stable density root, using the supplied slope."""
    return solve_in(target, pressure, slope, MIN_DENSITY, MAX_DENSITY)


def solve_in(
    target: float,
    pressure: Callable[[float], float],
    slope: Callable[[], float] | None,
    minimum: float,
    maximum: float,
) -> float:
    """Locate a mechanically stable high-density root within explicit bounds."""
    upper = maximum
    upper_residual = _residual(target, upper, pressure)
    upper_slope = float("nan") if slope is None else slope()
    for _ in range(MAX_SEARCH_ITERATIONS):
        lower = upper * SEARCH_FACTOR
        if lower < minimum:
            if minimum <= MIN_DENSITY or upper <= minimum:
                break
            lower = minimum
        lower_residual = _residual(target, lower, pressure)
        lower_slope = float("nan") if slope is None else slope()
        if _is_bracket(lower_residual, upper_residual):
            if slope is not None:
                density = _chebyshev_root(
                    target,
                    pressure,
                    slope,
                    lower,
                    upper,
                    lower_residual,
                    upper_residual,
                )
                if density == density:
                    return density
            return _bisect(target, lower, upper, pressure)
        # A negative-to-positive slope interval can hide two crossings even if both
        # endpoint pressures are above target.
        if (
            lower_residual > 0.0
            and upper_residual > 0.0
            and lower_slope < 0.0
            and upper_slope > 0.0
            and slope is not None
        ):
            recovered = _recover_hidden_root(
                target,
                pressure,
                slope,
                lower,
                upper,
                lower_slope,
                upper_slope,
            )
            if recovered == recovered:
                return recovered
        upper = lower
        upper_residual = lower_residual
        upper_slope = lower_slope
    return float("nan")


def _recover_hidden_root(
    target: float,
    pressure: Callable[[float], float],
    slope: Callable[[], float],
    lower: float,
    upper: float,
    lower_slope: float,
    upper_slope: float,
) -> float:
    """Check for a pressure minimum between two above-target endpoints."""
    center = 0.5 * (lower + upper)
    half_width = 0.5 * (upper - lower)
    at_center = _residual(target, center, pressure)
    center_slope = slope()
    linear = 0.5 * (upper_slope - lower_slope)
    quadratic = 0.5 * (upper_slope + lower_slope) - center_slope
    discriminant = linear * linear - 4.0 * quadratic * center_slope
    proxy_zero = divide(-2.0 * center_slope, linear + square_root(discriminant))
    use_proxy = abs(proxy_zero) < 1.0
    trial = center + half_width * proxy_zero if use_proxy else center
    at_trial = _residual(target, trial, pressure) if use_proxy else at_center
    slope_at_trial = slope() if use_proxy else center_slope

    lo = lower
    hi = upper
    for _ in range(32):
        if at_trial != at_trial or slope_at_trial != slope_at_trial:
            return float("nan")
        if at_trial <= 0.0:
            density = _bisect(target, trial, upper, pressure)
            if density == density:
                closure = _residual(target, density, pressure)
                if abs(closure) <= _pressure_tolerance(target) and slope() > 0.0:
                    return density
            return float("nan")
        if slope_at_trial < 0.0:
            lo = trial
        else:
            hi = trial
        trial = 0.5 * (lo + hi)
        if not lo < trial < hi:
            break
        at_trial = _residual(target, trial, pressure)
        slope_at_trial = slope()
    return float("nan")


def _chebyshev_root(
    target: float,
    pressure: Callable[[float], float],
    slope: Callable[[], float],
    lower: float,
    upper: float,
    left: float,
    right: float,
) -> float:
    """Interpolate the residual on a bracket using five Chebyshev-Lobatto nodes."""
    middle = 0.5 * (lower + upper)
    half_width = 0.5 * (upper - lower)
    node_offset = CHEBYSHEV_NODE_OFFSET
    inner_left = _residual(target, middle - half_width * node_offset, pressure)
    at_middle = _residual(target, middle, pressure)
    inner_right = _residual(target, middle + half_width * node_offset, pressure)

    even_endpoints = 0.5 * (left + right)
    odd_endpoints = 0.5 * (right - left)
    inner_sum = inner_left + inner_right
    inner_difference = inner_right - inner_left
    c0 = 0.25 * (even_endpoints + inner_sum + at_middle)
    c1 = 0.5 * (odd_endpoints + node_offset * inner_difference)
    c2 = 0.5 * (even_endpoints - at_middle)
    c3 = 0.5 * (odd_endpoints - node_offset * inner_difference)
    c4 = 0.25 * (even_endpoints - inner_sum + at_middle)
    # On [-1, 1], |T'_k| is bounded by k squared. This ensures one root of the proxy.
    if not c1 > 4.0 * abs(c2) + 9.0 * abs(c3) + 16.0 * abs(c4):
        return float("nan")

    lo = -1.0
    hi = 1.0
    for _ in range(24):
        x = 0.5 * (lo + hi)
        x2 = x * x
        proxy = (
            c0
            + x * (c1 + c3 * (4.0 * x2 - 3.0))
            + c2 * (2.0 * x2 - 1.0)
            + c4 * (8.0 * x2 * (x2 - 1.0) + 1.0)
        )
        if proxy <= 0.0:
            lo = x
        else:
            hi = x

    density = middle + half_width * 0.5 * (lo + hi)
    for _ in range(5):
        value = _residual(target, density, pressure)
        slope_at_density = slope()
        if value != value or slope_at_density != slope_at_density or slope_at_density <= 0.0:
            return float("nan")
        if abs(value) <= _pressure_tolerance(target):
            return density
        if value < 0.0:
            lower = density
        else:
            upper = density
        density -= divide(value, slope_at_density)
        if not lower < density < upper:
            return float("nan")
    return float("nan")


def _bisect(
    target: float,
    lower: float,
    upper: float,
    pressure: Callable[[float], float],
) -> float:
    """Refine a positive-slope pressure crossing by bisection."""
    lower_residual = _residual(target, lower, pressure)
    for _ in range(MAX_BISECTION_ITERATIONS):
        middle = 0.5 * (lower + upper)
        middle_residual = _residual(target, middle, pressure)
        if middle_residual != middle_residual:
            return float("nan")
        if abs(middle_residual) <= _pressure_tolerance(target):
            return middle
        if middle_residual <= 0.0:
            lower = middle
        else:
            upper = middle
    density = 0.5 * (lower + upper)
    final_residual = _residual(target, density, pressure)
    if lower_residual == lower_residual and abs(final_residual) <= 10.0 * _pressure_tolerance(
        target
    ):
        return density
    return float("nan")


def _residual(target: float, density: float, pressure: Callable[[float], float]) -> float:
    """The pressure residual at a trial density."""
    return pressure(density) - target


def _is_bracket(lower_residual: float, upper_residual: float) -> bool:
    """Whether endpoints bracket a positive-slope root."""
    return (
        lower_residual == lower_residual
        and upper_residual == upper_residual
        and lower_residual <= 0.0
        and upper_residual > 0.0
    )


def _pressure_tolerance(target: float) -> float:
    """The pressure convergence tolerance in kPa."""
    return max(1.0e-9, abs(target) * 1.0e-11)
