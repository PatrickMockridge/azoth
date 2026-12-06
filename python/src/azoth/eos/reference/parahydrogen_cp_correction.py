"""``eos.parahydrogen_cp_correction`` - equilibrium minus frozen-normal rotational Cp.

Spec: ``specs/calcs/eos/parahydrogen_cp_correction.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenCpCorrectionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import rotational_cp

CALC_ID = "eos.parahydrogen_cp_correction"


def parahydrogen_cp_correction(T: Q) -> ParahydrogenCpCorrectionResult:
    """The extra rotational heat capacity from spin-isomer equilibration at ``T``.

    Raises:
        OutOfRangeError: on a non-positive temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    correction = rotational_cp(values["T"], True) - rotational_cp(values["T"], False)

    return ParahydrogenCpCorrectionResult(
        heat_capacity=from_si(correction, "J/(kg*K)"),
        warnings=tuple(warnings),
    )
