"""The aqueous-amine correlations shared by the five ``eos.amine_*`` calculations.

One transcription of ``AmineKentEisenberg``'s apparent-equilibrium speciation and
``AmineHeatOfAbsorption``'s four heat correlations, including the fixed iteration
counts and the strict kinks the classes carry.
"""

from __future__ import annotations

import math
from collections.abc import Callable

from azoth.core.errors import InvalidInputError

DENSITY_BASE = 1000.0
DENSITY_SLOPE = 80.0
LITRES_PER_CUBIC_METRE = 1000.0
KPA_PER_BAR = 100.0
CO2_HYDRATION_A = 12092.1
CO2_HYDRATION_B = 36.7816
CO2_HYDRATION_C = 235.482
BICARBONATE_A = 12431.7
BICARBONATE_B = 35.4819
BICARBONATE_C = 220.067
WATER_ION_PRODUCT_A = 13445.9
WATER_ION_PRODUCT_B = 22.4773
WATER_ION_PRODUCT_C = 140.932
HENRY_PREEXPONENTIAL = 2.82e6
HENRY_TEMPERATURE = 2044.0
MEA_DISSOCIATION_OFFSET = -3.10
MEA_DISSOCIATION_TEMPERATURE = 5630.0
DEA_DISSOCIATION_OFFSET = -3.66
DEA_DISSOCIATION_TEMPERATURE = 5000.0
MDEA_DISSOCIATION_OFFSET = -6.40
MDEA_DISSOCIATION_TEMPERATURE = 4210.0
MEA_CARBAMATE_OFFSET = 3.90
MEA_CARBAMATE_TEMPERATURE = 1800.0
DEA_CARBAMATE_OFFSET = 4.80
DEA_CARBAMATE_TEMPERATURE = 1800.0
MAX_BISECTION = 200
MAX_INNER = 200
BISECTION_LOWER = 1.0e-14
BISECTION_UPPER = 1.0
INNER_RELATIVE_TOLERANCE = 1.0e-12
CARBON_FLOOR = 1.0e-30
MEA_LOW_KINK = 0.4
MEA_LOW_BASE = -84.0
MEA_LOW_SLOPE = 20.0
MEA_HIGH_BASE = -76.0
MEA_HIGH_SLOPE = 42.0
MEA_HIGH_SHIFT = 0.4
MEA_TEMPERATURE_REFERENCE = 313.15
MEA_TEMPERATURE_SLOPE = 0.06
MEA_CONCENTRATION_REFERENCE = 0.30
MEA_CONCENTRATION_SLOPE = 0.3
DEA_LOW_KINK = 0.35
DEA_LOW_BASE = -72.0
DEA_LOW_SLOPE = 15.0
DEA_HIGH_BASE = -66.8
DEA_HIGH_SLOPE = 35.0
DEA_HIGH_SHIFT = 0.35
DEA_TEMPERATURE_REFERENCE = 298.15
DEA_TEMPERATURE_SLOPE = 0.05
DEA_CONCENTRATION_REFERENCE = 0.30
DEA_CONCENTRATION_SLOPE = 0.25
MDEA_BASE = -55.0
MDEA_LOADING_SLOPE = 20.0
MDEA_TEMPERATURE_REFERENCE = 298.15
MDEA_TEMPERATURE_SLOPE = 0.04
MDEA_CONCENTRATION_REFERENCE = 0.50
MDEA_CONCENTRATION_SLOPE = 0.2
AMDEA_PIPERAZINE_FRACTION = 0.1
PIPERAZINE_BASE = -70.0
PIPERAZINE_LOADING_SLOPE = 15.0
PIPERAZINE_TEMPERATURE_REFERENCE = 298.15
PIPERAZINE_TEMPERATURE_SLOPE = 0.05
H2S_BASE_HEAT = -29.0
H2S_HEAT_CAPACITY_CHANGE = -40.0
H2S_REFERENCE_TEMPERATURE = 298.15
INTEGRATION_STEPS = 50
INTEGRATION_MIDPOINT = 0.5
KILOJOULES_PER_MOLE = 1000.0

SOLUBILITY_AMINES = ("mea", "dea", "mdea")
HEAT_AMINES = ("mea", "dea", "mdea", "amdea")


def solubility_amine(name: str) -> str:
    """The class's solubility-correlation amine name, or a refusal.

    Raises:
        InvalidInputError: on a name outside the class's three-value ``AmineType``.
    """
    if name not in SOLUBILITY_AMINES:
        raise InvalidInputError(
            "amine_type",
            f"{name} is not one of mea, dea or mdea; the class's AmineType has three values",
        )
    return name


def heat_amine(name: str) -> str:
    """The class's heat-correlation amine name, or a refusal.

    Raises:
        InvalidInputError: on a name outside the class's four-value ``AmineType``.
    """
    if name not in HEAT_AMINES:
        raise InvalidInputError("amine_type", f"{name} is not one of mea, dea, mdea or amdea")
    return name


def molarity(mass_fraction: float, molar_mass: float) -> float:
    """The class's molarity from a mass fraction and molar mass, mol/m3."""
    return mass_fraction * (DENSITY_BASE + DENSITY_SLOPE * mass_fraction) / molar_mass


def _co2_hydration(temperature: float) -> float:
    return math.exp(
        -CO2_HYDRATION_A / temperature - CO2_HYDRATION_B * math.log(temperature) + CO2_HYDRATION_C
    )


def _bicarbonate(temperature: float) -> float:
    return math.exp(
        -BICARBONATE_A / temperature - BICARBONATE_B * math.log(temperature) + BICARBONATE_C
    )


def _water_ion_product(temperature: float) -> float:
    return math.exp(
        -WATER_ION_PRODUCT_A / temperature
        - WATER_ION_PRODUCT_B * math.log(temperature)
        + WATER_ION_PRODUCT_C
    )


def _henry_co2(temperature: float) -> float:
    return HENRY_PREEXPONENTIAL * math.exp(-HENRY_TEMPERATURE / temperature)


def _amine_dissociation(kind: str, temperature: float) -> float:
    if kind == "mea":
        return math.exp(MEA_DISSOCIATION_OFFSET - MEA_DISSOCIATION_TEMPERATURE / temperature)
    if kind == "dea":
        return math.exp(DEA_DISSOCIATION_OFFSET - DEA_DISSOCIATION_TEMPERATURE / temperature)
    return math.exp(MDEA_DISSOCIATION_OFFSET - MDEA_DISSOCIATION_TEMPERATURE / temperature)


def _carbamate_reversion(kind: str, temperature: float) -> float:
    if kind == "mea":
        return math.exp(MEA_CARBAMATE_OFFSET - MEA_CARBAMATE_TEMPERATURE / temperature)
    if kind == "dea":
        return math.exp(DEA_CARBAMATE_OFFSET - DEA_CARBAMATE_TEMPERATURE / temperature)
    return math.nan


def _tertiary_residual(
    h: float,
    k1: float,
    k2: float,
    kw: float,
    kam: float,
    amine_molarity: float,
    carbon_total: float,
) -> float:
    oh = kw / h
    denom = 1.0 + k1 / h + k1 * k2 / (h * h)
    co2 = carbon_total / denom
    hco3 = k1 * co2 / h
    co3 = k2 * hco3 / h
    amine = amine_molarity / (1.0 + h / kam)
    amine_protonated = amine_molarity - amine
    return (h + amine_protonated) - (oh + hco3 + 2.0 * co3)


def _free_co2_at_h(
    h: float,
    k1: float,
    k2: float,
    kam: float,
    kc: float,
    amine_molarity: float,
    carbon_total: float,
) -> float:
    co2 = carbon_total
    for _ in range(MAX_INNER):
        hco3 = k1 * co2 / h
        co3 = k2 * hco3 / h
        amine = amine_molarity / (1.0 + h / kam + hco3 / kc)
        carbamate = amine * hco3 / kc
        carbon = co2 + hco3 + co3 + carbamate
        co2_new = co2 * carbon_total / max(carbon, CARBON_FLOOR)
        if abs(co2_new - co2) < INNER_RELATIVE_TOLERANCE * (co2 + INNER_RELATIVE_TOLERANCE):
            return co2_new
        co2 = co2_new
    return co2


def _carbamate_residual(
    h: float,
    k1: float,
    k2: float,
    kw: float,
    kam: float,
    kc: float,
    amine_molarity: float,
    carbon_total: float,
) -> float:
    free_co2 = _free_co2_at_h(h, k1, k2, kam, kc, amine_molarity, carbon_total)
    oh = kw / h
    hco3 = k1 * free_co2 / h
    co3 = k2 * hco3 / h
    amine = amine_molarity / (1.0 + h / kam + hco3 / kc)
    amine_protonated = amine * h / kam
    carbamate = amine * hco3 / kc
    return (h + amine_protonated) - (oh + hco3 + 2.0 * co3 + carbamate)


def _bisect(residual: Callable[[float], float]) -> float:
    lo = BISECTION_LOWER
    hi = BISECTION_UPPER
    res_lo = residual(lo)
    for _ in range(MAX_BISECTION):
        mid = math.sqrt(lo * hi)
        res_mid = residual(mid)
        if res_lo * res_mid <= 0.0:
            hi = mid
        else:
            lo = mid
            res_lo = res_mid
    return math.sqrt(lo * hi)


def co2_partial_pressure(kind: str, temperature: float, molarity: float, loading: float) -> float:
    """The Kent-Eisenberg CO2 partial pressure, bar."""
    if loading == 0.0:
        return 0.0
    amine_molarity = molarity / LITRES_PER_CUBIC_METRE
    carbon_total = loading * amine_molarity
    k1 = _co2_hydration(temperature)
    k2 = _bicarbonate(temperature)
    kw = _water_ion_product(temperature)
    kam = _amine_dissociation(kind, temperature)
    if kind == "mdea":

        def tertiary(h: float) -> float:
            return _tertiary_residual(h, k1, k2, kw, kam, amine_molarity, carbon_total)

        h = _bisect(tertiary)
        denom = 1.0 + k1 / h + k1 * k2 / (h * h)
        free_co2 = carbon_total / denom
        pkpa = _henry_co2(temperature) * free_co2
    else:
        kc = _carbamate_reversion(kind, temperature)

        def carbamate(h: float) -> float:
            return _carbamate_residual(h, k1, k2, kw, kam, kc, amine_molarity, carbon_total)

        h = _bisect(carbamate)
        free_co2 = _free_co2_at_h(h, k1, k2, kam, kc, amine_molarity, carbon_total)
        pkpa = _henry_co2(temperature) * free_co2
    return pkpa / KPA_PER_BAR


def _mea_heat(mass_fraction: float, loading: float, temperature: float) -> float:
    if loading < MEA_LOW_KINK:
        base = MEA_LOW_BASE + MEA_LOW_SLOPE * loading
    else:
        base = MEA_HIGH_BASE + MEA_HIGH_SLOPE * (loading - MEA_HIGH_SHIFT)
    return base * (
        1.0 + MEA_CONCENTRATION_SLOPE * (mass_fraction - MEA_CONCENTRATION_REFERENCE)
    ) + MEA_TEMPERATURE_SLOPE * (temperature - MEA_TEMPERATURE_REFERENCE)


def _dea_heat(mass_fraction: float, loading: float, temperature: float) -> float:
    if loading < DEA_LOW_KINK:
        base = DEA_LOW_BASE + DEA_LOW_SLOPE * loading
    else:
        base = DEA_HIGH_BASE + DEA_HIGH_SLOPE * (loading - DEA_HIGH_SHIFT)
    return base * (
        1.0 + DEA_CONCENTRATION_SLOPE * (mass_fraction - DEA_CONCENTRATION_REFERENCE)
    ) + DEA_TEMPERATURE_SLOPE * (temperature - DEA_TEMPERATURE_REFERENCE)


def _mdea_heat(mass_fraction: float, loading: float, temperature: float) -> float:
    base = MDEA_BASE + MDEA_LOADING_SLOPE * loading
    return base * (
        1.0 + MDEA_CONCENTRATION_SLOPE * (mass_fraction - MDEA_CONCENTRATION_REFERENCE)
    ) + MDEA_TEMPERATURE_SLOPE * (temperature - MDEA_TEMPERATURE_REFERENCE)


def co2_heat(kind: str, mass_fraction: float, loading: float, temperature: float) -> float:
    """The differential CO2 heat of absorption, kJ/mol CO2 (negative)."""
    if kind == "mea":
        return _mea_heat(mass_fraction, loading, temperature)
    if kind == "dea":
        return _dea_heat(mass_fraction, loading, temperature)
    if kind == "mdea":
        return _mdea_heat(mass_fraction, loading, temperature)
    piperazine = (
        PIPERAZINE_BASE
        + PIPERAZINE_LOADING_SLOPE * loading
        + PIPERAZINE_TEMPERATURE_SLOPE * (temperature - PIPERAZINE_TEMPERATURE_REFERENCE)
    )
    return (1.0 - AMDEA_PIPERAZINE_FRACTION) * _mdea_heat(
        mass_fraction, loading, temperature
    ) + AMDEA_PIPERAZINE_FRACTION * piperazine


def h2s_heat(temperature: float) -> float:
    """The class's H2S heat of absorption, kJ/mol H2S (negative)."""
    return (
        H2S_BASE_HEAT
        + H2S_HEAT_CAPACITY_CHANGE * (temperature - H2S_REFERENCE_TEMPERATURE) / KILOJOULES_PER_MOLE
    )


def total_heat(kind: str, mass_fraction: float, loading: float, temperature: float) -> float:
    """The class's 50-step midpoint total heat, kJ per mol amine (positive)."""
    d_alpha = loading / INTEGRATION_STEPS
    total = 0.0
    for step in range(INTEGRATION_STEPS):
        alpha = (step + INTEGRATION_MIDPOINT) * d_alpha
        total += abs(co2_heat(kind, mass_fraction, alpha, temperature)) * d_alpha
    return total
