"""The De Boer plot's boundaries and risk arithmetic, shared by the two ids.

The source is ``DeBoerAsphalteneScreening`` at NeqSim ``0e34f48``. The quadratics answer
bar at a density in kg/m3; the mirror modules convert at the boundary.
"""

from __future__ import annotations

from azoth.core.result import DeBoerRisk

SEVERE = (3.5e-3, -4.0, 1250.0)
SLIGHT = (2.0e-3, -2.3, 720.0)
NO_PROBLEM = (1.2e-3, -1.2, 350.0)

#: The class's minimum critical undersaturation, bar; its unreachable fallback.
MINIMUM_CRITICAL_BAR = 50.0

#: The class's own description of each band.
DESCRIPTIONS = {
    DeBoerRisk.NO_PROBLEM: "No Problem - Asphaltene precipitation unlikely",
    DeBoerRisk.SLIGHT_PROBLEM: "Slight Problem - Minor asphaltene issues possible",
    DeBoerRisk.MODERATE_PROBLEM: "Moderate Problem - Asphaltene management recommended",
    DeBoerRisk.SEVERE_PROBLEM: "Severe Problem - Significant asphaltene precipitation expected",
}


def _quadratic(density: float, coefficients: tuple[float, float, float]) -> float:
    a, b, c = coefficients
    return a * density * density + b * density + c


def boundaries_bar(density: float) -> tuple[float, float, float]:
    """The three undersaturation boundaries in bar, ordered and capped.

    The fitted no-problem curve lies above the slight curve between about 587 and
    788 kg/m3, so it is capped at the slight boundary; the severe boundary is raised to
    the slight one where the fits cross.
    """
    severe = _quadratic(density, SEVERE)
    slight = _quadratic(density, SLIGHT)
    no_problem = min(_quadratic(density, NO_PROBLEM), slight)
    return no_problem, slight, max(severe, slight)


def classify(delta_bar: float, bounds: tuple[float, float, float]) -> DeBoerRisk:
    """The class's risk classification, by the capped boundaries."""
    if delta_bar >= max(0.0, bounds[2]):
        return DeBoerRisk.SEVERE_PROBLEM
    if delta_bar >= max(0.0, bounds[1]):
        return DeBoerRisk.MODERATE_PROBLEM
    if delta_bar >= max(0.0, bounds[0]):
        return DeBoerRisk.SLIGHT_PROBLEM
    return DeBoerRisk.NO_PROBLEM


def risk_index(delta_bar: float, critical_bar: float, asphaltene_content: float) -> float:
    """The undersaturation over the critical one, scaled by the content and floored at zero.

    2 wt% asphaltenes leave the index unchanged and 5 wt% double it; the multiplier is
    floored at 0.5. A critical undersaturation that is not positive falls back to 50 bar.
    """
    critical = critical_bar if critical_bar > 0.0 else MINIMUM_CRITICAL_BAR
    index = delta_bar / critical
    if asphaltene_content > 0.0:
        index *= max(0.5, 1.0 + (asphaltene_content - 0.02) / 0.03)
    return max(0.0, index)
