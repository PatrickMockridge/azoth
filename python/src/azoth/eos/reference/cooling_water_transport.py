"""``eos.cooling_water_transport`` - liquid water and seawater viscosity and conductivity.

```text
rho_w = 1/v_IF97(T,P)
mu    = mu_w(T,rho_w) (1 + a(T) s + b(T) s^2)
lambda = lambda_w(T,rho_w) + Delta_lambda(T,p,s)
```

Spec: ``specs/calcs/eos/cooling_water_transport.toml``. The background functions are
IAPWS R12-08/R15-11 without critical enhancement, the multiplier is Sharqawy et al.
(2010), and the increment is IAPWS G10-15.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import OutOfRangeError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import CoolingWaterTransportResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference.water_phase import R as IF97_R
from azoth.eos.reference.water_phase import _properties

CALC_ID = "eos.cooling_water_transport"

#: IAPWS R12-08 Table 2: ``(temperature exponent, density exponent, coefficient)``.
VISCOSITY = (
    (0, 0, 0.520094),
    (1, 0, 0.0850895),
    (2, 0, -1.08374),
    (3, 0, -0.289555),
    (0, 1, 0.222531),
    (1, 1, 0.999115),
    (2, 1, 1.88797),
    (3, 1, 1.26613),
    (5, 1, 0.120573),
    (0, 2, -0.281378),
    (1, 2, -0.906851),
    (2, 2, -0.772479),
    (3, 2, -0.489837),
    (4, 2, -0.257040),
    (0, 3, 0.161913),
    (1, 3, 0.257399),
    (0, 4, -0.0325372),
    (3, 4, 0.0698452),
    (4, 5, 0.00872102),
    (3, 6, -0.00435673),
    (5, 6, -0.000593264),
)

#: IAPWS R15-11 Table 2: rows are temperature exponents, columns density exponents.
CONDUCTIVITY = (
    (1.60397357, -0.646013523, 0.111443906, 0.102997357, -0.0504123634, 0.00609859258),
    (2.33771842, -2.78843778, 1.53616167, -0.463045512, 0.0832827019, -0.00719201245),
    (2.19650529, -4.54580785, 3.55777244, -1.40944978, 0.275418278, -0.0205938816),
    (-1.21051378, 1.60812989, -0.621178141, 0.0716373224, 0.0, 0.0),
    (-2.7203370, 4.57586331, -3.18369245, 1.1168348, -0.19268305, 0.012913842),
)


def _water_viscosity(temperature: float, density: float) -> float:
    """The IAPWS R12-08 background viscosity, Pa*s, no critical enhancement."""
    t = temperature / 647.096
    r = density / 322.0
    dilute = (
        100.0
        * math.sqrt(t)
        / (1.67752 + 2.20462 / t + 0.6366564 / (t * t) - 0.241605 / (t * t * t))
    )
    total = 0.0
    for i, j, n in VISCOSITY:
        total += n * (1.0 / t - 1.0) ** i * (r - 1.0) ** j
    return dilute * math.exp(r * total) * 1.0e-6


def _water_conductivity(temperature: float, density: float) -> float:
    """The IAPWS R15-11 background conductivity, W/(m*K), no critical enhancement."""
    t = temperature / 647.096
    r = density / 322.0
    dilute = math.sqrt(t) / (
        0.002443221
        + 0.01323095 / t
        + 0.006770357 / (t * t)
        - 0.003454586 / (t * t * t)
        + 0.0004096266 / (t * t * t * t)
    )
    total = 0.0
    for i, row in enumerate(CONDUCTIVITY):
        for j, n in enumerate(row):
            total += n * (1.0 / t - 1.0) ** i * (r - 1.0) ** j
    return dilute * math.exp(r * total) * 1.0e-3


def _conductivity_increment(
    temperature: float, pressure_mpa: float, salinity_g_per_kg: float
) -> float:
    """The IAPWS G10-15 saline conductivity increment, W/(m*K)."""
    t = temperature - 273.15
    a = (-7.180891e-5 + 1.831971e-7 * pressure_mpa) * math.exp(
        (1.048077e-3 - 4.494722e-6 * pressure_mpa) * t
    )
    b = (0.1463375 + 9.208586e-4 * pressure_mpa) * math.exp(
        (-3.086908e-3 + 1.798489e-5 * pressure_mpa) * t
    )
    return float(a * salinity_g_per_kg ** (1.0 + b))


def cooling_water_transport(T: Q, P: Q, salinity: float) -> CoolingWaterTransportResult:
    """The cooling-water and seawater viscosity and thermal conductivity.

    Args:
        T: absolute temperature, 273.15-353 K.
        P: absolute pressure, 1e5-1.2e7 Pa.
        salinity: Reference-Composition Salinity as a mass fraction, kg/kg solution.

    Returns:
        The viscosity, the thermal conductivity and the IF97 pure-water density.

    Raises:
        OutOfRangeError: outside the cooling envelope, for a non-finite input, or when
            the reference density leaves 900-1200 kg/m3.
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

    pressure_mpa = values["P"] / 1.0e6
    props = _properties(pressure_mpa, values["T"])
    density = 1.0 / (IF97_R * values["T"] * props["z"] / (pressure_mpa * 1000.0))
    if not 900.0 <= density <= 1200.0:
        raise OutOfRangeError(
            "reference_water_density",
            density,
            "the class's waterViscosity/waterConductivity envelopes require 900-1200 kg/m3",
        )

    t_celsius = values["T"] - 273.15
    a = 1.540913604 + 0.019981117208 * t_celsius - 9.5203865864e-5 * t_celsius * t_celsius
    b = 7.9739318223 - 0.075614568881 * t_celsius + 4.7237011074e-4 * t_celsius * t_celsius
    salinity_g_per_kg = salinity * 1000.0
    viscosity = _water_viscosity(values["T"], density) * (
        1.0 + a * salinity + b * salinity * salinity
    )
    thermal_conductivity = _water_conductivity(values["T"], density) + _conductivity_increment(
        values["T"], pressure_mpa, salinity_g_per_kg
    )

    apply_checks(checks.derived, lambda _name: None, warnings)

    return CoolingWaterTransportResult(
        viscosity=from_si(viscosity, "Pa*s"),
        thermal_conductivity=from_si(thermal_conductivity, "W/(m*K)"),
        reference_water_density=from_si(density, "kg/m**3"),
        warnings=tuple(warnings),
    )
