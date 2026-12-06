"""``eos.hydride_equilibrium_fugacity`` - the hydrogen fugacity at desorption equilibrium.

Spec: ``specs/calcs/eos/hydride_equilibrium_fugacity.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrideEquilibriumFugacityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydride_screening import GAS_CONSTANT, STANDARD_FUGACITY

CALC_ID = "eos.hydride_equilibrium_fugacity"

_STANDARD_FUGACITY_PA = 100000.0


def hydride_equilibrium_fugacity(
    T: Q, desorption_enthalpy: Q, desorption_entropy: Q
) -> HydrideEquilibriumFugacityResult:
    """The hydrogen fugacity at which the desorption reaction is at equilibrium.

    Raises:
        OutOfRangeError: on a non-positive temperature, enthalpy or entropy, or where
            the exponential leaves the finite positive range.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "desorption_enthalpy": input_to_si(spec, "desorption_enthalpy", desorption_enthalpy),
        "desorption_entropy": input_to_si(spec, "desorption_entropy", desorption_entropy),
    }
    apply_checks(checks.on_input, values.get, warnings)

    ln_fugacity = (
        values["desorption_entropy"] - values["desorption_enthalpy"] / values["T"]
    ) / GAS_CONSTANT
    apply_checks(
        checks.derived,
        lambda name: ln_fugacity if name == "ln_fugacity" else None,
        warnings,
    )

    fugacity_bar = STANDARD_FUGACITY * math.exp(ln_fugacity)

    return HydrideEquilibriumFugacityResult(
        fugacity=from_si(fugacity_bar * _STANDARD_FUGACITY_PA, "bar"),
        warnings=tuple(warnings),
    )
