"""``eos.bet_adsorption`` - the BET multilayer isotherm over the adsorption parameter table.

Spec: ``specs/calcs/eos/bet_adsorption.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import BetAdsorptionResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._adsorption_parameters import lookup

CALC_ID = "eos.bet_adsorption"

MAX_LAYERS = 2147483647.0
DEFAULT_C = 100.0
DEFAULT_SURFACE_AREA = 1000.0
MONOLAYER_FACTOR = 0.162


def bet_adsorption(
    component: str,
    partial_pressure: Q,
    T: Q,
    saturation_pressure: Q,
    max_layers: float | None = None,
    molar_mass: Q | None = None,
    solid: str | None = None,
) -> BetAdsorptionResult:
    """One component's BET surface excess on a solid.

    Raises:
        InvalidInputError: on a non-integral layer count, a missing molar mass on the
            default path, or a non-finite result.
        OutOfRangeError: on a negative partial pressure, a non-positive temperature or
            saturation pressure, or a non-positive molar mass.
    """
    solid_name = solid if solid is not None else "AC"
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    pressure_si = input_to_si(spec, "partial_pressure", partial_pressure)
    temperature = input_to_si(spec, "T", T)
    saturation_si = input_to_si(spec, "saturation_pressure", saturation_pressure)
    molar_mass_si = None if molar_mass is None else input_to_si(spec, "molar_mass", molar_mass)

    values = {
        "partial_pressure": pressure_si,
        "T": temperature,
        "saturation_pressure": saturation_si,
        "molar_mass": molar_mass_si,
    }
    apply_checks(checks.on_input, values.get, warnings)

    if not math.isfinite(pressure_si) or not math.isfinite(temperature):
        raise InvalidInputError(
            "partial_pressure", "the class requires finite pressure and temperature"
        )
    if not math.isfinite(saturation_si):
        raise InvalidInputError(
            "saturation_pressure",
            "the relative pressure divides by a finite saturation pressure",
        )
    if max_layers is not None and (
        not math.isfinite(max_layers) or max_layers != math.floor(max_layers)
    ):
        raise InvalidInputError(
            "max_layers", "the class's maxLayers is an int; a non-integral value is not one"
        )
    layers = MAX_LAYERS if max_layers is None else float(max_layers)

    pressure_bar = pressure_si / 1.0e5
    saturation_bar = saturation_si / 1.0e5
    x = pressure_bar / saturation_bar

    row = lookup(component, solid_name)
    if row is None:
        if molar_mass_si is None:
            raise InvalidInputError(
                "molar_mass",
                "the class's default monolayer capacity reads the component's molar mass",
            )
        q_monolayer = DEFAULT_SURFACE_AREA * 1.0e-3 / (molar_mass_si * MONOLAYER_FACTOR)
        c_bet = DEFAULT_C
        parameters_found = False
    else:
        q_monolayer = row.qmax
        c_bet = row.c_bet
        parameters_found = True

    if x >= 1.0:
        surface_excess = q_monolayer * layers
    elif x <= 0.0:
        surface_excess = 0.0
    elif layers < MAX_LAYERS:
        xn = x**layers
        xn1 = x ** (layers + 1.0)
        numerator = q_monolayer * c_bet * x * (1.0 - (layers + 1.0) * xn + layers * xn1)
        denominator = (1.0 - x) * (1.0 + (c_bet - 1.0) * x - c_bet * xn1)
        value = numerator / denominator
        surface_excess = 0.0 if value < 0.0 else value
    else:
        numerator = q_monolayer * c_bet * x
        denominator = (1.0 - x) * (1.0 - x + c_bet * x)
        value = numerator / denominator
        surface_excess = 0.0 if value < 0.0 else value
    number_of_layers = 0.0 if q_monolayer < 1.0e-20 else surface_excess / q_monolayer

    if not math.isfinite(surface_excess) or not math.isfinite(number_of_layers):
        raise InvalidInputError(
            "saturation_pressure", "the isotherm produced a non-finite surface excess"
        )

    return BetAdsorptionResult(
        surface_excess=from_si(surface_excess, "mol/kg"),
        number_of_layers=number_of_layers,
        q_monolayer=from_si(q_monolayer, "mol/kg"),
        c_bet=c_bet,
        relative_pressure=x,
        parameters_found=parameters_found,
        warnings=tuple(warnings),
    )
