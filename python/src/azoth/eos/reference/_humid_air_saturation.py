"""The water saturation pressure the humid-air reference kernels share.

The Wagner-Pruss liquid series above the triple point, and the two-term
ice-sublimation fit below it. Spec:
``specs/calcs/eos/humid_air_saturation_pressure.toml``.
"""

from __future__ import annotations

import math

CRITICAL_TEMPERATURE_K = 647.096
CRITICAL_PRESSURE_PA = 22_064_000.0
TRIPLE_POINT_TEMPERATURE_K = 273.16
_TRIPLE_POINT_PRESSURE_PA = 611.657
_LIQUID_COEFFICIENTS = (
    -7.85951783,
    1.84408259,
    -11.7866497,
    22.6807411,
    -15.9618719,
    1.80122502,
)

#: The molar-mass ratio ``M_w/M_da`` the humidity-ratio relations use.
EPSILON = 0.621945


def saturation_pressure_water(temperature_k: float) -> float:
    """The saturation pressure of water, Pa.

    The liquid series at and above the triple point, the ice fit below it. Above the
    critical temperature the fractional power of a negative is not a real number and
    the answer is ``nan``; at zero the ice fit answers infinity, and below zero ``nan``.
    """
    if temperature_k >= TRIPLE_POINT_TEMPERATURE_K:
        theta = 1.0 - temperature_k / CRITICAL_TEMPERATURE_K
        if theta < 0.0:
            return math.nan
        a1, a2, a3, a4, a5, a6 = _LIQUID_COEFFICIENTS
        ln_p = (
            CRITICAL_TEMPERATURE_K
            / temperature_k
            * (
                a1 * theta
                + a2 * theta**1.5
                + a3 * theta**3
                + a4 * theta**3.5
                + a5 * theta**4
                + a6 * theta**7.5
            )
        )
        try:
            return CRITICAL_PRESSURE_PA * math.exp(ln_p)
        except OverflowError:
            return math.inf
    theta = temperature_k / TRIPLE_POINT_TEMPERATURE_K
    if theta <= 0.0:
        return math.inf if theta == 0.0 else math.nan
    ln_p = (
        -13.928169 * (1.0 - theta**-1.5)
        - 34.7078238 * (1.0 - theta**1.5)
        + math.log(_TRIPLE_POINT_PRESSURE_PA)
    )
    try:
        return math.exp(ln_p)
    except OverflowError:
        return math.inf
