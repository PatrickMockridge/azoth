"""``eos.sips_adsorption`` - the Sips isotherm over the adsorption parameter table.

Spec: ``specs/calcs/eos/sips_adsorption.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SipsAdsorptionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._adsorption_parameters import corrected, lookup

CALC_ID = "eos.sips_adsorption"

DEFAULT_Q_MAX = 5.0
DEFAULT_K = 0.1
DEFAULT_N = 1.2
DEFAULT_TEMPERATURE_REFERENCE = 298.15
DEFAULT_HEAT_OF_ADSORPTION = -20000.0


def sips_adsorption(
    component: str,
    partial_pressure: Q,
    T: Q,
    solid: str | None = None,
) -> SipsAdsorptionResult:
    """One component's Sips surface excess on a solid.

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
        q_max, k, n, heat, reference, parameters_found = (
            DEFAULT_Q_MAX,
            DEFAULT_K,
            DEFAULT_N,
            DEFAULT_HEAT_OF_ADSORPTION,
            DEFAULT_TEMPERATURE_REFERENCE,
            False,
        )
    else:
        q_max, k, n, heat, reference, parameters_found = (
            row.qmax,
            row.k_sips,
            row.n_sips,
            row.dh_ads,
            row.tempref,
            True,
        )

    k_corrected = corrected(k, heat, values["T"], reference)
    if pressure_bar > 0.0 and n > 0.0:
        k_pow = (k_corrected * pressure_bar) ** (1.0 / n)
        surface_excess = q_max * k_pow / (1.0 + k_pow)
    else:
        surface_excess = 0.0
    coverage = 0.0 if q_max < 1.0e-20 else surface_excess / q_max

    if not math.isfinite(surface_excess):
        raise InvalidInputError(
            "partial_pressure", "the isotherm produced a non-finite surface excess"
        )

    return SipsAdsorptionResult(
        surface_excess=from_si(surface_excess, "mol/kg"),
        coverage=coverage,
        q_max=from_si(q_max, "mol/kg"),
        n_sips=n,
        heat_of_adsorption=from_si(heat, "J/mol"),
        reference_temperature=from_si(reference, "K"),
        parameters_found=parameters_found,
        warnings=tuple(warnings),
    )
