"""``eos.seawater_properties`` - the IAPWS-08 saline Gibbs energy over IF97 water.

```text
x = sqrt(S/S_scale), tau = (T - 273.15)/40, pi = (P - 101325)/1e8
g_saline = sum N x^i tau^j pi^k
g = g_saline + g_IF97,  h = g - T g_T,  cp = -T g_TT
```

Spec: ``specs/calcs/eos/seawater_properties.toml``. The 64 coefficient rows are
IAPWS R13-08 Table 2 as NeqSim's ``SeawaterProperties.COEFFICIENTS`` carries them;
the water reference is the same IF97 Region 1 Gibbs derivative that
``azoth.eos.reference.water_phase`` ports.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SeawaterPropertiesResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.water_phase import MOLAR_MASS, R, _gamma1

CALC_ID = "eos.seawater_properties"

#: The reduced-salinity scale, ``0.03516504*40/35``, from IAPWS R13-08 Table 1.
SALINITY_SCALE = 0.03516504 * 40.0 / 35.0

#: IAPWS R13-08 Table 2: ``(salinity exponent, temperature exponent, pressure
#: exponent, coefficient J/kg)``.
COEFFICIENTS = (
    (1, 0, 0, 5812.81456626732),
    (2, 0, 0, 1416.27648484197),
    (3, 0, 0, -2432.14662381794),
    (4, 0, 0, 2025.80115603697),
    (5, 0, 0, -1091.66841042967),
    (6, 0, 0, 374.601237877840),
    (7, 0, 0, -48.5891069025409),
    (1, 1, 0, 851.226734946706),
    (2, 1, 0, 168.072408311545),
    (3, 1, 0, -493.407510141682),
    (4, 1, 0, 543.835333000098),
    (5, 1, 0, -196.028306689776),
    (6, 1, 0, 36.7571622995805),
    (2, 2, 0, 880.031352997204),
    (3, 2, 0, -43.0664675978042),
    (4, 2, 0, -68.5572509204491),
    (2, 3, 0, -225.267649263401),
    (3, 3, 0, -10.0227370861875),
    (4, 3, 0, 49.3667694856254),
    (2, 4, 0, 91.4260447751259),
    (3, 4, 0, 0.875600661808945),
    (4, 4, 0, -17.1397577419788),
    (2, 5, 0, -21.6603240875311),
    (4, 5, 0, 2.49697009569508),
    (2, 6, 0, 2.13016970847183),
    (2, 0, 1, -3310.49154044839),
    (3, 0, 1, 199.459603073901),
    (4, 0, 1, -54.7919133532887),
    (5, 0, 1, 36.0284195611086),
    (2, 1, 1, 729.116529735046),
    (3, 1, 1, -175.292041186547),
    (4, 1, 1, -22.6683558512829),
    (2, 2, 1, -860.764303783977),
    (3, 2, 1, 383.058066002476),
    (2, 3, 1, 694.244814133268),
    (3, 3, 1, -460.319931801257),
    (2, 4, 1, -297.728741987187),
    (3, 4, 1, 234.565187611355),
    (2, 0, 2, 384.794152978599),
    (3, 0, 2, -52.2940909281335),
    (4, 0, 2, -4.08193978912261),
    (2, 1, 2, -343.956902961561),
    (3, 1, 2, 83.1923927801819),
    (2, 2, 2, 337.409530269367),
    (3, 2, 2, -54.1917262517112),
    (2, 3, 2, -204.889641964903),
    (2, 4, 2, 74.7261411387560),
    (2, 0, 3, -96.5324320107458),
    (3, 0, 3, 68.0444942726459),
    (4, 0, 3, -30.1755111971161),
    (2, 1, 3, 124.687671116248),
    (3, 1, 3, -29.4830643494290),
    (2, 2, 3, -178.314556207638),
    (3, 2, 3, 25.6398487389914),
    (2, 3, 3, 113.561697840594),
    (2, 4, 3, -36.4872919001588),
    (2, 0, 4, 15.8408172766824),
    (3, 0, 4, -3.41251932441282),
    (2, 1, 4, -31.6569643860730),
    (2, 2, 4, 44.2040358308000),
    (2, 3, 4, -11.1282734326413),
    (2, 0, 5, -2.62480156590992),
    (2, 1, 5, 7.04658803315449),
    (2, 2, 5, -7.92001547211682),
)


def _saline_gibbs_derivative(
    temperature: float,
    pressure_bara: float,
    salinity_g_per_kg: float,
    temperature_order: int,
    pressure_order: int,
) -> float:
    """The saline Gibbs energy or one derivative, J/kg per K and per Pa."""
    if salinity_g_per_kg == 0.0:
        return 0.0
    x = math.sqrt(salinity_g_per_kg / 1000.0 / SALINITY_SCALE)
    tau = (temperature - 273.15) / 40.0
    pi = (pressure_bara * 1.0e5 - 101325.0) / 1.0e8
    total = 0.0
    for i, j, k, n in COEFFICIENTS:
        if j < temperature_order or k < pressure_order:
            continue
        term = n * (x * x * math.log(x) if i == 1 else x**i)
        for order in range(temperature_order):
            term *= (j - order) / 40.0
        for order in range(pressure_order):
            term *= (k - order) / 1.0e8
        total += term * tau ** (j - temperature_order) * pi ** (k - pressure_order)
    return total


def _if97_liquid_gibbs_derivative(
    pressure_mpa: float, temperature: float, temperature_order: int, pressure_order: int
) -> float:
    """The IF97 Region 1 Gibbs derivative, J/kg per K and per Pa."""
    pi = pressure_mpa / 16.53
    tau = 1386.0 / temperature
    g = _gamma1(pi, tau)
    if (temperature_order, pressure_order) == (0, 0):
        return R * temperature * g["g"] * 1000.0
    if (temperature_order, pressure_order) == (1, 0):
        return R * (g["g"] - tau * g["gt"]) * 1000.0
    if (temperature_order, pressure_order) == (2, 0):
        return R * tau * tau / temperature * g["gtt"] * 1000.0
    if (temperature_order, pressure_order) == (0, 1):
        return R * temperature / 16530.0 * g["gp"]
    if (temperature_order, pressure_order) == (1, 1):
        return R / 16530.0 * (g["gp"] - tau * g["gpt"])
    if (temperature_order, pressure_order) == (0, 2):
        return R * temperature / (16.53 * 16.53 * 1.0e9) * g["gpp"]
    # claim-ok: test_python_and_rust_agree
    raise AssertionError("the calc reads only derivative orders up to two")


def _gibbs_derivative(
    temperature: float,
    pressure_bara: float,
    salinity_g_per_kg: float,
    temperature_order: int,
    pressure_order: int,
) -> float:
    return _saline_gibbs_derivative(
        temperature, pressure_bara, salinity_g_per_kg, temperature_order, pressure_order
    ) + _if97_liquid_gibbs_derivative(
        pressure_bara / 10.0, temperature, temperature_order, pressure_order
    )


def _within_pressure_reference_range(temperature: float, salinity_g_per_kg: float) -> bool:
    return (
        math.isfinite(temperature)
        and math.isfinite(salinity_g_per_kg)
        and 273.15 <= temperature <= 353.0
        and salinity_g_per_kg >= 0.0
        and (salinity_g_per_kg == 0.0 or (temperature <= 313.0 and salinity_g_per_kg <= 42.0))
    )


def seawater_properties(T: Q, P: Q, salinity: float) -> SeawaterPropertiesResult:
    """The seawater Gibbs energy, enthalpy and heat capacity on the IAPWS-08 surface.

    Args:
        T: absolute temperature, 273.15-353 K.
        P: absolute pressure, 1e5-1.2e7 Pa.
        salinity: Reference-Composition Salinity as a mass fraction, kg/kg solution.

    Returns:
        The saline and total Gibbs energies, the enthalpy and the heat capacity, and
        the oceanographic pressure-reference flag.

    Raises:
        OutOfRangeError: outside the cooling envelope or for a non-finite input.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "salinity": salinity,
    }
    apply_checks(checks.on_input, values.get, warnings)

    pressure_bara = values["P"] / 1.0e5
    salinity_g_per_kg = salinity * 1000.0
    saline = _saline_gibbs_derivative(
        values["T"], pressure_bara, salinity_g_per_kg, 0, 0
    )
    gibbs = _gibbs_derivative(values["T"], pressure_bara, salinity_g_per_kg, 0, 0)
    enthalpy = gibbs - values["T"] * _gibbs_derivative(
        values["T"], pressure_bara, salinity_g_per_kg, 1, 0
    )
    heat_capacity = -values["T"] * _gibbs_derivative(
        values["T"], pressure_bara, salinity_g_per_kg, 2, 0
    )

    apply_checks(checks.derived, lambda _name: None, warnings)

    return SeawaterPropertiesResult(
        saline_gibbs=from_si(saline * MOLAR_MASS, "J/mol"),
        gibbs=from_si(gibbs * MOLAR_MASS, "J/mol"),
        enthalpy=from_si(enthalpy * MOLAR_MASS, "J/mol"),
        heat_capacity=from_si(heat_capacity * MOLAR_MASS, "J/(mol*K)"),
        within_pressure_reference_range=_within_pressure_reference_range(
            values["T"], salinity_g_per_kg
        ),
        warnings=tuple(warnings),
    )
