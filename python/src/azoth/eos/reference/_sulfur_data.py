"""NIST-JANAF sulfur species data and the Meyer vapour-pressure table.

Shared by the five sulfur reference kernels. Spec:
``specs/calcs/eos/sulfur_*.toml``.
"""

from __future__ import annotations

import math

from azoth.eos.reference.pr_molar_volume import MOLAR_GAS_CONSTANT as R

REFERENCE_TEMPERATURE_K = 298.15
STANDARD_PRESSURE_BAR = 1.0
MIN_VAPOUR_PRESSURE_TEMPERATURE_K = 312.15
MAX_VAPOUR_PRESSURE_TEMPERATURE_K = 1308.15
MIN_S8_TEMPERATURE_K = 298.0
MAX_S8_TEMPERATURE_K = 6000.0

VAPOUR_PRESSURE_TEMPERATURE_K = (
    312.15,
    331.95,
    354.25,
    380.05,
    414.15,
    459.15,
    518.05,
    601.15,
    717.76,
    768.15,
    847.15,
    917.15,
    994.15,
    1073.15,
    1106.15,
    1209.15,
    1308.15,
)

VAPOUR_PRESSURE_BAR = (
    1.33322e-8,
    1.33322e-7,
    1.33322e-6,
    1.33322e-5,
    1.33322e-4,
    1.33322e-3,
    1.33322e-2,
    1.33322e-1,
    1.01325,
    2.02650,
    5.06625,
    10.1325,
    20.2650,
    40.5300,
    50.6625,
    101.325,
    202.650,
)

#: ``(atoms, enthalpy_298 J/mol, entropy_298 J/(mol*K), heat_capacity J/(mol*K))``.
SPECIES = (
    (2, 128_600.0, 228.165, 32.1),
    (3, 141_500.0, 269.5, 57.8),
    (4, 145_800.0, 310.6, 70.0),
    (5, 109_400.0, 308.6, 89.5),
    (6, 101_900.0, 354.1, 111.6),
    (7, 113_700.0, 407.7, 133.5),
    (8, 100_420.0, 430.31, 155.0),
)


def s8_heat_capacity(temperature_k: float) -> float:
    """The S8 Shomate heat capacity at a temperature inside 298-6000 K, J/(mol*K)."""
    t = temperature_k / 1000.0
    return 180.6697 + 1.918988 * t - 0.520130 * t * t + 0.044394 * t * t * t - 2.270155 / (t * t)


def _s8_enthalpy_increment(temperature_k: float) -> float:
    t = temperature_k / 1000.0
    r = REFERENCE_TEMPERATURE_K / 1000.0
    return 1000.0 * (
        180.6697 * (t - r)
        + 1.918988 / 2.0 * (t * t - r * r)
        - 0.520130 / 3.0 * (t**3 - r**3)
        + 0.044394 / 4.0 * (t**4 - r**4)
        - 2.270155 * (1.0 / r - 1.0 / t)
    )


def _s8_entropy_increment(temperature_k: float) -> float:
    t = temperature_k / 1000.0
    r = REFERENCE_TEMPERATURE_K / 1000.0
    return (
        180.6697 * math.log(t / r)
        + 1.918988 * (t - r)
        - 0.520130 / 2.0 * (t * t - r * r)
        + 0.044394 / 3.0 * (t**3 - r**3)
        + 2.270155 / 2.0 * (1.0 / (t * t) - 1.0 / (r * r))
    )


def gibbs_energy(species: tuple[int, float, float, float], temperature_k: float) -> float:
    """The ideal-gas Gibbs energy of one allotrope at ``temperature_k``, J/mol."""
    atoms, enthalpy_298, entropy_298, heat_capacity = species
    if atoms == 8:
        bounded = max(MIN_S8_TEMPERATURE_K, min(MAX_S8_TEMPERATURE_K, temperature_k))
        enthalpy = enthalpy_298 + _s8_enthalpy_increment(bounded)
        entropy = entropy_298 + _s8_entropy_increment(bounded)
    else:
        enthalpy = enthalpy_298 + heat_capacity * (temperature_k - REFERENCE_TEMPERATURE_K)
        entropy = entropy_298 + heat_capacity * math.log(temperature_k / REFERENCE_TEMPERATURE_K)
    return enthalpy - temperature_k * entropy


def log_sum_of_species_activities(temperature_k: float, chemical_potential: float) -> float:
    """The stable log-sum-exp of the seven species activities at a chemical potential."""
    exponents = []
    for species in SPECIES:
        atoms = species[0]
        exponents.append(
            (atoms * chemical_potential - gibbs_energy(species, temperature_k))
            / (R * temperature_k)
        )
    maximum = max(exponents)
    scaled_sum = sum(math.exp(exponent - maximum) for exponent in exponents)
    return maximum + math.log(scaled_sum)


def allotrope_distribution(temperature_k: float, pressure_bar: float) -> tuple[list[float], float]:
    """The equilibrium mole fractions of S2-S8 and the mean atom count."""
    target_log_pressure = math.log(pressure_bar / STANDARD_PRESSURE_BAR)
    lower = -1.0e6
    upper = 1.0e6
    for _ in range(200):
        chemical_potential = 0.5 * (lower + upper)
        if log_sum_of_species_activities(temperature_k, chemical_potential) > target_log_pressure:
            upper = chemical_potential
        else:
            lower = chemical_potential
    chemical_potential = 0.5 * (lower + upper)
    normalization = log_sum_of_species_activities(temperature_k, chemical_potential)
    fractions = []
    mean = 0.0
    for species in SPECIES:
        atoms = species[0]
        exponent = (atoms * chemical_potential - gibbs_energy(species, temperature_k)) / (
            R * temperature_k
        )
        fraction = math.exp(exponent - normalization)
        fractions.append(fraction)
        mean += atoms * fraction
    return fractions, mean


def vapour_pressure_bar(temperature_k: float) -> float:
    """The sulfur vapour pressure at a temperature inside the table, bar."""
    for i in range(len(VAPOUR_PRESSURE_TEMPERATURE_K) - 1):
        lower_temperature = VAPOUR_PRESSURE_TEMPERATURE_K[i]
        upper_temperature = VAPOUR_PRESSURE_TEMPERATURE_K[i + 1]
        if temperature_k <= upper_temperature:
            inverse_temperature = 1.0 / temperature_k
            inverse_lower = 1.0 / lower_temperature
            inverse_upper = 1.0 / upper_temperature
            fraction = (inverse_temperature - inverse_lower) / (inverse_upper - inverse_lower)
            log_pressure = math.log(VAPOUR_PRESSURE_BAR[i]) + fraction * (
                math.log(VAPOUR_PRESSURE_BAR[i + 1]) - math.log(VAPOUR_PRESSURE_BAR[i])
            )
            return math.exp(log_pressure)
    return VAPOUR_PRESSURE_BAR[-1]


def dew_point_temperature_k(pressure_bar: float) -> float:
    """The sulfur dew point at a partial pressure inside the table, K."""
    lower = MIN_VAPOUR_PRESSURE_TEMPERATURE_K
    upper = MAX_VAPOUR_PRESSURE_TEMPERATURE_K
    for _ in range(100):
        trial = 0.5 * (lower + upper)
        if vapour_pressure_bar(trial) > pressure_bar:
            upper = trial
        else:
            lower = trial
    return 0.5 * (lower + upper)
