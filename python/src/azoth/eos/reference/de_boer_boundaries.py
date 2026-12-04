"""``eos.de_boer_boundaries`` - the De Boer plot's three undersaturation boundaries.

Spec: ``specs/models/eos/de_boer_boundaries.toml``. The coefficients and the cap are
``azoth.eos.reference.de_boer``'s.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import DeBoerBoundariesResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.de_boer import boundaries_bar

CALC_ID = "eos.de_boer_boundaries"

PASCALS_PER_BAR = 1.0e5


def de_boer_boundaries(density: Q) -> DeBoerBoundariesResult:
    """The three undersaturation boundaries at a density, in Pa.

    Args:
        density: the crude's in-situ density.

    Returns:
        The no-problem, slight and severe boundaries.

    Raises:
        OutOfRangeError: if the density is outside the spec's hard range.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> round(de_boer_boundaries(q(700.0, "kg/m**3")).no_problem_pressure.magnitude)
        9000000
    """
    spec = _models_gen.model(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"density": input_to_si(spec, "density", density)}
    apply_checks(checks.on_input, values.get, warnings)

    no_problem, slight, severe = boundaries_bar(values["density"])

    return DeBoerBoundariesResult(
        no_problem_pressure=from_si(no_problem * PASCALS_PER_BAR, "Pa"),
        slight_pressure=from_si(slight * PASCALS_PER_BAR, "Pa"),
        severe_pressure=from_si(severe * PASCALS_PER_BAR, "Pa"),
        warnings=tuple(warnings),
    )
