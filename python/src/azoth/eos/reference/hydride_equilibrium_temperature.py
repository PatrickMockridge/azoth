"""``eos.hydride_equilibrium_temperature`` - the temperature at desorption equilibrium.

Spec: ``specs/calcs/eos/hydride_equilibrium_temperature.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrideEquilibriumTemperatureResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydride_screening import GAS_CONSTANT

CALC_ID = "eos.hydride_equilibrium_temperature"

_STANDARD_FUGACITY_PA = 100000.0


def hydride_equilibrium_temperature(
    hydrogen_fugacity: Q, desorption_enthalpy: Q, desorption_entropy: Q
) -> HydrideEquilibriumTemperatureResult:
    """The temperature at which the desorption reaction is at equilibrium.

    Raises:
        OutOfRangeError: on a non-positive fugacity, enthalpy or entropy, or where the
            denominator is not positive.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "hydrogen_fugacity": input_to_si(spec, "hydrogen_fugacity", hydrogen_fugacity),
        "desorption_enthalpy": input_to_si(spec, "desorption_enthalpy", desorption_enthalpy),
        "desorption_entropy": input_to_si(spec, "desorption_entropy", desorption_entropy),
    }
    apply_checks(checks.on_input, values.get, warnings)

    fugacity_denominator = values["desorption_entropy"] - GAS_CONSTANT * math.log(
        values["hydrogen_fugacity"] / _STANDARD_FUGACITY_PA
    )
    apply_checks(
        checks.derived,
        lambda name: fugacity_denominator if name == "fugacity_denominator" else None,
        warnings,
    )

    return HydrideEquilibriumTemperatureResult(
        t=from_si(values["desorption_enthalpy"] / fugacity_denominator, "K"),
        warnings=tuple(warnings),
    )
