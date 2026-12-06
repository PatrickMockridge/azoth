"""``eos.sulfur_s8_heat_capacity`` - the NIST Shomate S8 ideal-gas heat capacity.

Spec: ``specs/calcs/eos/sulfur_s8_heat_capacity.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SulfurS8HeatCapacityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._sulfur_data import s8_heat_capacity

CALC_ID = "eos.sulfur_s8_heat_capacity"


def sulfur_s8_heat_capacity(T: Q) -> SulfurS8HeatCapacityResult:
    """The S8 ideal-gas heat capacity on an S8 molecule basis, J/(mol*K).

    Raises:
        OutOfRangeError: on a temperature outside the Shomate fit's 298-6000 K.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    return SulfurS8HeatCapacityResult(
        heat_capacity=from_si(s8_heat_capacity(values["T"]), "J/(mol*K)"),
        warnings=tuple(warnings),
    )
