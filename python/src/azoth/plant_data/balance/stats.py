"""The few statistical functions the balance tests need, without a SciPy dependency."""

from __future__ import annotations

import math

import numpy as np

__all__ = ["chi2_isf", "chi2_sf", "theilslopes_slope"]


def _gammaincc(a: float, x: float) -> float:
    """Regularised upper incomplete gamma Q(a, x)."""
    if x <= 0.0:
        return 1.0
    if x < a + 1.0:
        ap = a
        total = 1.0 / a
        delta = total
        for _ in range(1000):
            ap += 1.0
            delta *= x / ap
            total += delta
            if abs(delta) < abs(total) * 1e-15:
                break
        p = total * math.exp(-x + a * math.log(x) - math.lgamma(a))
        return max(0.0, min(1.0, 1.0 - p))
    tiny = 1e-300
    b = x + 1.0 - a
    c = 1.0 / tiny
    d = 1.0 / b
    h = d
    for i in range(1, 1000):
        an = -i * (i - a)
        b += 2.0
        d = an * d + b
        if abs(d) < tiny:
            d = tiny
        c = b + an / c
        if abs(c) < tiny:
            c = tiny
        d = 1.0 / d
        delta = d * c
        h *= delta
        if abs(delta - 1.0) < 1e-15:
            break
    return max(0.0, min(1.0, math.exp(-x + a * math.log(x) - math.lgamma(a)) * h))


def chi2_sf(x: float, dof: float) -> float:
    if dof <= 0:
        return 1.0
    if x <= 0:
        return 1.0
    return _gammaincc(dof / 2.0, x / 2.0)


def chi2_isf(probability: float, dof: float) -> float:
    """Inverse survival function: x with P(X > x) = probability."""
    if dof <= 0:
        return 0.0
    lo, hi = 0.0, max(20.0, dof + 10.0 * math.sqrt(max(dof, 1.0)))
    while chi2_sf(hi, dof) > probability:
        hi *= 2.0
        if hi > 1e12:
            break
    for _ in range(200):
        mid = 0.5 * (lo + hi)
        if chi2_sf(mid, dof) > probability:
            lo = mid
        else:
            hi = mid
    return hi


def theilslopes_slope(y, x) -> float:
    """The Theil-Sen slope: median of pairwise slopes over distinct x."""
    y = np.asarray(y, dtype=float)
    x = np.asarray(x, dtype=float)
    if len(x) < 2:
        return 0.0
    dx = x[None, :] - x[:, None]
    dy = y[None, :] - y[:, None]
    mask = np.triu(np.abs(dx) > 1e-15, 1)
    if not mask.any():
        return 0.0
    return float(np.median(dy[mask] / dx[mask]))
