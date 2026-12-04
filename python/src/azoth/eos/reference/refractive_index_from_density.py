"""``eos.refractive_index_from_density`` - the refractive index from oil density.

Spec: ``specs/models/eos/refractive_index_from_density.toml``. The correlation is
``azoth.eos.reference.refractive_index``'s.
"""

from __future__ import annotations

from azoth import _models_gen
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import RefractiveIndexFromDensityResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.refractive_index import from_density

CALC_ID = "eos.refractive_index_from_density"


def refractive_index_from_density(density: Q) -> RefractiveIndexFromDensityResult:
    """The refractive index estimated from a density.

    Args:
        density: the oil's density at the conditions.

    Returns:
        The estimated refractive index.

    Raises:
        OutOfRangeError: if the density is outside the spec's hard range.

    Example:
        >>> import azoth
        >>> q = azoth.ureg.Quantity
        >>> round(refractive_index_from_density(q(800.0, "kg/m**3")).refractive_index, 12)
        1.472929214793
    """
    spec = _models_gen.model(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"density": input_to_si(spec, "density", density)}
    apply_checks(checks.on_input, values.get, warnings)

    return RefractiveIndexFromDensityResult(
        refractive_index=from_density(values["density"]),
        warnings=tuple(warnings),
    )
