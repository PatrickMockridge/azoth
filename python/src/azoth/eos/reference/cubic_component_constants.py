"""``eos.cubic_component_constants`` - Redlich-Kwong's and SRK's ``a`` and ``b``.

Spec: ``specs/calcs/eos/cubic_component_constants.toml``. ``ComponentSrk`` and
``ComponentRK`` state the same Omega pair.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CubicComponentConstantsResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._association import R

CALC_ID = "eos.cubic_component_constants"


def cubic_component_constants(tc: Q, pc: Q, cubic: str) -> CubicComponentConstantsResult:
    """The dimensional ``a`` and ``b`` of a Redlich-Kwong or SRK component."""
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    tc_si = input_to_si(spec, "tc", tc)
    pc_si = input_to_si(spec, "pc", pc)
    apply_checks(checks.on_input, {"tc": tc_si, "pc": pc_si}.get, warnings)
    if cubic not in ("srk", "rk"):
        raise InvalidInputError("cubic", f"is {cubic!r}; it is 'srk' or 'rk'")

    root = 2.0 ** (1.0 / 3.0)
    a = 1.0 / (9.0 * (root - 1.0)) * R * R * tc_si * tc_si / pc_si
    b = (root - 1.0) / 3.0 * R * tc_si / pc_si
    return CubicComponentConstantsResult(
        a=from_si(a, "Pa*m**6/mol**2"),
        b=from_si(b, "m**3/mol"),
        warnings=tuple(warnings),
    )
