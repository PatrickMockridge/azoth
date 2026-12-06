"""``eos.parahydrogen_conductivity_factor`` - the bounded conductivity correction.

Spec: ``specs/calcs/eos/parahydrogen_conductivity_factor.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import ParahydrogenConductivityFactorResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydrogen_rotational import (
    conductivity_factor,
    equilibrium_para_fraction,
)

CALC_ID = "eos.parahydrogen_conductivity_factor"


def parahydrogen_conductivity_factor(
    T: Q, para_fraction: float | None = None
) -> ParahydrogenConductivityFactorResult:
    """The multiplier for normal-hydrogen thermal conductivity.

    Args:
        T: hydrogen temperature.
        para_fraction: the composition to correct for; ``None`` uses the equilibrium
            fraction at ``T``.

    Raises:
        OutOfRangeError: on a non-positive temperature, or on a supplied para fraction
            that is not finite and in ``[0, 1]``.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {"T": input_to_si(spec, "T", T)}
    apply_checks(checks.on_input, values.get, warnings)

    if para_fraction is None:
        fraction = equilibrium_para_fraction(values["T"])
    else:
        if not math.isfinite(para_fraction) or not 0.0 <= para_fraction <= 1.0:
            raise OutOfRangeError(
                "para_fraction",
                para_fraction,
                "a para fraction must be finite and in the range [0, 1]",
            )
        fraction = para_fraction

    return ParahydrogenConductivityFactorResult(
        factor=conductivity_factor(values["T"], fraction),
        warnings=tuple(warnings),
    )
