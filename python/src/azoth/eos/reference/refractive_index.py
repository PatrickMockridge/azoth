"""The refractive-index screens' arithmetic, shared by the three ids.

The source is ``RefractiveIndexAsphalteneScreening`` at NeqSim ``0e34f48``.
"""

from __future__ import annotations

import math

from azoth.core.result import RiStability

#: The class's epsilon, added to every SARA fraction before the ratios and the effects.
SARA_EPSILON = 1.0e-10

#: The class's specific gravity reference density, kg/m3.
WATER_DENSITY = 1000.0

#: The class's own description of each band.
DESCRIPTIONS = {
    RiStability.VERY_STABLE: "Very Stable - Large RI margin, precipitation very unlikely",
    RiStability.STABLE: "Stable - Adequate RI margin for normal operations",
    RiStability.MARGINAL: "Marginal - Small RI margin, monitor during pressure changes",
    RiStability.UNSTABLE: "Unstable - RI near or below onset, precipitation likely",
    RiStability.HIGHLY_UNSTABLE: (
        "Highly Unstable - RI well below onset, severe precipitation expected"
    ),
}


def from_density(density: float) -> float:
    """The refractive index from density, by the Lorentz-Lorenz form the class uses.

    ``n2`` is floored at one, so a density past the correlation's domain answers 1.0.
    """
    specific_gravity = density / WATER_DENSITY
    fri = 0.2898 * specific_gravity + 0.07602 * specific_gravity * specific_gravity
    n_squared = (1.0 + 2.0 * fri) / (1.0 - fri)
    return math.sqrt(max(n_squared, 1.0))


def onset_from_sara(saturates: float, aromatics: float, resins: float, asphaltenes: float) -> float:
    """The onset refractive index from SARA fractions, as the class uses them.

    The fractions are not renormalised; each is raised by 1e-10, and that epsilon is
    inside the effects as well as the two ratios. The answer is clamped to [1.42, 1.55].
    """
    saturates += SARA_EPSILON
    aromatics += SARA_EPSILON
    resins += SARA_EPSILON
    asphaltenes += SARA_EPSILON

    saturate_aromatic_ratio = saturates / (saturates + aromatics)
    resin_asphaltene_ratio = resins / asphaltenes

    onset = (
        1.442
        + 0.10 * asphaltenes
        + 0.12 * (saturate_aromatic_ratio - 0.45)
        - 0.008 * min(max(resin_asphaltene_ratio - 1.5, 0.0), 6.0)
    )
    return min(max(onset, 1.42), 1.55)


def classify(margin: float) -> RiStability:
    """The class's stability classification, by strict ``>`` on the margin."""
    if margin > 0.03:
        return RiStability.VERY_STABLE
    if margin > 0.02:
        return RiStability.STABLE
    if margin > 0.01:
        return RiStability.MARGINAL
    if margin > 0.0:
        return RiStability.UNSTABLE
    return RiStability.HIGHLY_UNSTABLE


def dilution_ratio(heptane_fraction_at_onset: float | None) -> float | None:
    """The critical dilution ratio, absent unless the heptane fraction is in ``(0, 1)``."""
    if heptane_fraction_at_onset is None:
        return None
    if not 0.0 < heptane_fraction_at_onset < 1.0:
        return None
    return heptane_fraction_at_onset / (1.0 - heptane_fraction_at_onset)
