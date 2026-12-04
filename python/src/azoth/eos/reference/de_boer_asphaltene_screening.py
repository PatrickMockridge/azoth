"""``eos.de_boer_asphaltene_screening`` - the De Boer plot's screening of a crude.

Spec: ``specs/models/eos/de_boer_asphaltene_screening.toml``. The boundaries and the risk
arithmetic are ``azoth.eos.reference.de_boer``'s.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import DeBoerAsphalteneScreeningResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.de_boer import (
    DESCRIPTIONS,
    MINIMUM_CRITICAL_BAR,
    boundaries_bar,
    classify,
    risk_index,
)

CALC_ID = "eos.de_boer_asphaltene_screening"

PASCALS_PER_BAR = 1.0e5
BARS_PER_PASCAL = 1.0e-5
WATER_DENSITY = 1000.0


def de_boer_asphaltene_screening(
    reservoir_pressure: Q,
    saturation_pressure: Q,
    in_situ_density: Q,
    asphaltene_content: float | None = None,
) -> DeBoerAsphalteneScreeningResult:
    """The undersaturation, API gravity, risk index and De Boer classification of a crude.

    Args:
        reservoir_pressure: the reservoir pressure.
        saturation_pressure: the crude's saturation (bubble-point) pressure.
        in_situ_density: the crude's in-situ density.
        asphaltene_content: the asphaltene weight fraction; ``None`` is zero.

    Returns:
        The undersaturation, the critical undersaturation, the API gravity, the risk
        index and the classification.

    Raises:
        OutOfRangeError: if an input is outside the spec's hard range.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> r = de_boer_asphaltene_screening(
        ...     q(400.0, "bar"), q(150.0, "bar"), q(800.0, "kg/m**3"))
        >>> r.risk.value
        'moderate_problem'
    """
    spec = _models_gen.model(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "reservoir_pressure": input_to_si(spec, "reservoir_pressure", reservoir_pressure),
        "saturation_pressure": input_to_si(spec, "saturation_pressure", saturation_pressure),
        "in_situ_density": input_to_si(spec, "in_situ_density", in_situ_density),
    }
    apply_checks(checks.on_input, values.get, warnings)

    delta_bar = (values["reservoir_pressure"] - values["saturation_pressure"]) * BARS_PER_PASCAL
    bounds = boundaries_bar(values["in_situ_density"])
    critical_bar = bounds[0] if bounds[0] > 0.0 else MINIMUM_CRITICAL_BAR
    content = 0.0 if asphaltene_content is None else float(asphaltene_content)

    risk = classify(delta_bar, bounds)
    specific_gravity = values["in_situ_density"] / WATER_DENSITY
    api_gravity = None if specific_gravity <= 0.0 else 141.5 / specific_gravity - 131.5

    return DeBoerAsphalteneScreeningResult(
        undersaturation_pressure=from_si(delta_bar * PASCALS_PER_BAR, "Pa"),
        critical_undersaturation_pressure=from_si(critical_bar * PASCALS_PER_BAR, "Pa"),
        api_gravity=api_gravity,
        risk_index=risk_index(delta_bar, bounds[0], content),
        risk=risk,
        risk_description=DESCRIPTIONS[risk],
        warnings=tuple(warnings),
    )
