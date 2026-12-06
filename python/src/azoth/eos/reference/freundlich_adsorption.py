"""``eos.freundlich_adsorption`` - the Freundlich isotherm over the adsorption parameter table.

Spec: ``specs/calcs/eos/freundlich_adsorption.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import FreundlichAdsorptionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._adsorption_parameters import corrected, lookup

CALC_ID = "eos.freundlich_adsorption"

DEFAULT_K = 2.0
DEFAULT_N = 2.0
DEFAULT_TEMPERATURE_REFERENCE = 298.15
DEFAULT_HEAT_OF_ADSORPTION = -20000.0


def freundlich_adsorption(
    component: str,
    partial_pressure: Q,
    T: Q,
    solid: str | None = None,
) -> FreundlichAdsorptionResult:
    """One component's Freundlich surface excess on a solid.

    Raises:
        InvalidInputError: on a non-finite result.
        OutOfRangeError: on a negative partial pressure or a non-positive temperature.
    """
    solid_name = solid if solid is not None else "AC"
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "partial_pressure": input_to_si(spec, "partial_pressure", partial_pressure),
        "T": input_to_si(spec, "T", T),
    }
    apply_checks(checks.on_input, values.get, warnings)

    if not all(math.isfinite(value) for value in values.values()):
        raise InvalidInputError(
            "partial_pressure", "the class requires finite pressure and temperature"
        )

    pressure_bar = values["partial_pressure"] / 1.0e5
    row = lookup(component, solid_name)
    if row is None:
        k, n, heat, reference, parameters_found = (
            DEFAULT_K,
            DEFAULT_N,
            DEFAULT_HEAT_OF_ADSORPTION,
            DEFAULT_TEMPERATURE_REFERENCE,
            False,
        )
    else:
        k, n, heat, reference, parameters_found = (
            row.k_freundlich,
            row.n_freundlich,
            row.dh_ads,
            row.tempref,
            True,
        )

    k_corrected = corrected(k, heat, values["T"], reference)
    if pressure_bar > 0.0 and n > 0.0:
        surface_excess = k_corrected * pressure_bar ** (1.0 / n)
    else:
        surface_excess = 0.0

    if not math.isfinite(surface_excess):
        raise InvalidInputError(
            "partial_pressure", "the isotherm produced a non-finite surface excess"
        )

    return FreundlichAdsorptionResult(
        surface_excess=from_si(surface_excess, "mol/kg"),
        n_freundlich=n,
        heat_of_adsorption=from_si(heat, "J/mol"),
        reference_temperature=from_si(reference, "K"),
        parameters_found=parameters_found,
        warnings=tuple(warnings),
    )
