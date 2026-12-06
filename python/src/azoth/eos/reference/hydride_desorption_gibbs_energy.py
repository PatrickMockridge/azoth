"""``eos.hydride_desorption_gibbs_energy`` - the Gibbs energy of hydrogen desorption.

Spec: ``specs/calcs/eos/hydride_desorption_gibbs_energy.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrideDesorptionGibbsEnergyResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydride_screening import GAS_CONSTANT

CALC_ID = "eos.hydride_desorption_gibbs_energy"

_STANDARD_FUGACITY_PA = 100000.0


def hydride_desorption_gibbs_energy(
    T: Q,
    hydrogen_fugacity: Q,
    desorption_enthalpy: Q,
    desorption_entropy: Q,
) -> HydrideDesorptionGibbsEnergyResult:
    """The Gibbs energy of hydrogen desorption at a stated temperature and fugacity.

    Raises:
        OutOfRangeError: on a non-positive temperature, fugacity, enthalpy or entropy.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "hydrogen_fugacity": input_to_si(spec, "hydrogen_fugacity", hydrogen_fugacity),
        "desorption_enthalpy": input_to_si(spec, "desorption_enthalpy", desorption_enthalpy),
        "desorption_entropy": input_to_si(spec, "desorption_entropy", desorption_entropy),
    }
    apply_checks(checks.on_input, values.get, warnings)

    gibbs_energy = (
        values["desorption_enthalpy"]
        - values["T"] * values["desorption_entropy"]
        + GAS_CONSTANT * values["T"] * math.log(values["hydrogen_fugacity"] / _STANDARD_FUGACITY_PA)
    )

    return HydrideDesorptionGibbsEnergyResult(
        gibbs_energy=from_si(gibbs_energy, "J/mol"),
        warnings=tuple(warnings),
    )
