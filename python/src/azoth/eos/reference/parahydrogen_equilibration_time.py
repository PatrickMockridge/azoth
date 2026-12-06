"""``eos.parahydrogen_equilibration_time`` - the catalyst screening time constant.

Spec: ``specs/calcs/eos/parahydrogen_equilibration_time.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenEquilibrationTimeResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import equilibration_time

CALC_ID = "eos.parahydrogen_equilibration_time"


def parahydrogen_equilibration_time(T: Q, catalyst: str) -> ParahydrogenEquilibrationTimeResult:
    """The first-order para/ortho equilibration time on one catalyst family.

    Raises:
        OutOfRangeError: on a non-positive temperature.
        InvalidInputError: on an unknown catalyst name, or the class's no-catalyst
            family, whose answer is infinite.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    return ParahydrogenEquilibrationTimeResult(
        time=from_si(equilibration_time(values["T"], catalyst), "s"),
        warnings=tuple(warnings),
    )
