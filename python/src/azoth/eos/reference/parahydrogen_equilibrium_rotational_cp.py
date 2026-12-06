"""``eos.parahydrogen_equilibrium_rotational_cp`` - the equilibrium rotational Cp.

Spec: ``specs/calcs/eos/parahydrogen_equilibrium_rotational_cp.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenEquilibriumRotationalCpResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import rotational_cp

CALC_ID = "eos.parahydrogen_equilibrium_rotational_cp"


def parahydrogen_equilibrium_rotational_cp(
    T: Q,
) -> ParahydrogenEquilibriumRotationalCpResult:
    """The rotational heat capacity of spin-equilibrated hydrogen at ``T``.

    Raises:
        OutOfRangeError: on a non-positive temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    return ParahydrogenEquilibriumRotationalCpResult(
        heat_capacity=from_si(rotational_cp(values["T"], True), "J/(kg*K)"),
        warnings=tuple(warnings),
    )
