"""``eos.parahydrogen_equilibrium_fraction`` - the equilibrium para-hydrogen fraction.

Spec: ``specs/calcs/eos/parahydrogen_equilibrium_fraction.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenEquilibriumFractionResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import equilibrium_para_fraction

CALC_ID = "eos.parahydrogen_equilibrium_fraction"


def parahydrogen_equilibrium_fraction(T: Q) -> ParahydrogenEquilibriumFractionResult:
    """The equilibrium para fraction of molecular hydrogen at ``T``.

    Raises:
        OutOfRangeError: on a non-positive temperature.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    return ParahydrogenEquilibriumFractionResult(
        para_fraction=equilibrium_para_fraction(values["T"]),
        warnings=tuple(warnings),
    )
