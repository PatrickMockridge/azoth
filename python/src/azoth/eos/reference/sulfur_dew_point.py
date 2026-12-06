"""``eos.sulfur_dew_point`` - the bisection inversion of the sulfur table.

Spec: ``specs/calcs/eos/sulfur_dew_point.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SulfurDewPointResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._sulfur_data import dew_point_temperature_k

CALC_ID = "eos.sulfur_dew_point"


def sulfur_dew_point(sulfur_partial_pressure: Q) -> SulfurDewPointResult:
    """The sulfur dew-point temperature, K.

    Raises:
        OutOfRangeError: on a partial pressure outside the table's ends.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "sulfur_partial_pressure": input_to_si(
            spec, "sulfur_partial_pressure", sulfur_partial_pressure
        )
    }
    apply_checks(checks.on_input, values.get, warnings)

    pressure_bar = values["sulfur_partial_pressure"] / 1.0e5
    return SulfurDewPointResult(
        dew_point=from_si(dew_point_temperature_k(pressure_bar), "K"),
        warnings=tuple(warnings),
    )
