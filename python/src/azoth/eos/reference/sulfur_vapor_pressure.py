"""``eos.sulfur_vapor_pressure`` - the Meyer sulfur vapour-pressure table.

Spec: ``specs/calcs/eos/sulfur_vapor_pressure.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SulfurVaporPressureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._sulfur_data import vapour_pressure_bar

CALC_ID = "eos.sulfur_vapor_pressure"


def sulfur_vapor_pressure(T: Q) -> SulfurVaporPressureResult:
    """The equilibrium sulfur vapour pressure, Pa.

    Raises:
        OutOfRangeError: on a temperature outside the table's 312.15-1308.15 K.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    return SulfurVaporPressureResult(
        vapour_pressure=from_si(vapour_pressure_bar(values["T"]) * 1.0e5, "Pa"),
        warnings=tuple(warnings),
    )
