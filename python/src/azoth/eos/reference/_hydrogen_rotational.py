"""The rigid-rotor partition sums and screening correlations shared by the eight
``eos.parahydrogen_*`` calculations.

One transcription of the para/ortho class's loop, its finite-difference heat capacity,
its conductivity factor and its catalyst table.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError

#: The molar gas constant, J/(mol*K).
GAS_CONSTANT = 8.314462618
#: The hydrogen rotational temperature, K.
ROTATIONAL_TEMPERATURE = 85.3
#: The room-temperature normal para fraction.
NORMAL_PARA_FRACTION = 0.25
#: The ortho family's nuclear-spin weight.
ORTHO_SPIN_WEIGHT = 3.0
#: The highest rotational quantum number the class sums.
MAX_ROTATIONAL_QUANTUM_NUMBER = 80
#: The hydrogen molar mass, kg/mol.
MOLAR_MASS_H2 = 2.01588e-3
#: The catalyst table's reference temperature, K.
REFERENCE_CONVERSION_TEMPERATURE = 77.0
#: The conductivity factor's coefficient.
CONDUCTIVITY_COEFFICIENT = 0.08
#: The conductivity factor's logistic midpoint, K.
CONDUCTIVITY_MIDPOINT = 120.0
#: The conductivity factor's logistic scale, K.
CONDUCTIVITY_SCALE = 20.0
#: The conductivity factor's lower clamp.
CONDUCTIVITY_MIN_FACTOR = 0.90
#: The conductivity factor's upper clamp.
CONDUCTIVITY_MAX_FACTOR = 1.04
#: The heat capacity's step floor, K.
CP_STEP_FLOOR = 0.01
#: The heat capacity's relative step.
CP_STEP_RELATIVE = 1.0e-4
#: The equilibration time's lower clamp, s.
MIN_CONVERSION_TIME = 1.0
#: The equilibration time's upper clamp, s.
MAX_CONVERSION_TIME = 1.0e12

_CATALYSTS = {
    "activated_charcoal": (1800.0, 180.0),
    "hydrous_ferric_oxide": (600.0, 140.0),
    "paramagnetic_oxide": (300.0, 120.0),
}


def partition(temperature: float, para: bool) -> tuple[float, float]:
    """The class's partition sum over even (para) or odd (ortho) ``j``.

    Returns ``(q, average_energy)`` with the energy in J/mol.
    """
    start = 0 if para else 1
    q = 0.0
    energy_weighted = 0.0
    for j in range(start, MAX_ROTATIONAL_QUANTUM_NUMBER + 1, 2):
        j_term = j * (j + 1.0)
        degeneracy = 2.0 * j + 1.0
        boltzmann = math.exp(-ROTATIONAL_TEMPERATURE * j_term / temperature)
        weight = degeneracy * boltzmann
        q += weight
        energy_weighted += weight * GAS_CONSTANT * ROTATIONAL_TEMPERATURE * j_term
    return q, energy_weighted / q


def equilibrium_para_fraction(temperature: float) -> float:
    """The equilibrium para fraction at ``temperature``."""
    para, _ = partition(temperature, True)
    ortho, _ = partition(temperature, False)
    return para / (para + ORTHO_SPIN_WEIGHT * ortho)


def rotational_energy(temperature: float, para_fraction: float) -> float:
    """The rotational energy of a mixture at a fixed para fraction, J/mol."""
    _, para = partition(temperature, True)
    _, ortho = partition(temperature, False)
    return para_fraction * para + (1.0 - para_fraction) * ortho


def rotational_cp(temperature: float, equilibrium: bool) -> float:
    """The class's finite-difference rotational heat capacity, J/(kg*K)."""
    delta = max(CP_STEP_FLOOR, temperature * CP_STEP_RELATIVE)

    def energy(state: float) -> float:
        fraction = equilibrium_para_fraction(state) if equilibrium else NORMAL_PARA_FRACTION
        return rotational_energy(state, fraction)

    if temperature - delta <= 0.0:
        return (energy(temperature + delta) - energy(temperature)) / delta / MOLAR_MASS_H2
    return (
        (energy(temperature + delta) - energy(temperature - delta)) / (2.0 * delta) / MOLAR_MASS_H2
    )


def conductivity_factor(temperature: float, para_fraction: float) -> float:
    """The bounded thermal-conductivity correction factor."""
    cryogenic_weight = 1.0 / (
        1.0 + math.exp((temperature - CONDUCTIVITY_MIDPOINT) / CONDUCTIVITY_SCALE)
    )
    enrichment = (para_fraction - NORMAL_PARA_FRACTION) / (1.0 - NORMAL_PARA_FRACTION)
    factor = 1.0 - CONDUCTIVITY_COEFFICIENT * cryogenic_weight * enrichment
    return max(CONDUCTIVITY_MIN_FACTOR, min(CONDUCTIVITY_MAX_FACTOR, factor))


def equilibration_time(temperature: float, catalyst: str) -> float:
    """The class's first-order equilibration time, s.

    Raises:
        InvalidInputError: on the class's no-catalyst family, whose answer is infinite,
            or on an unknown name.
    """
    try:
        reference_time, activation_temperature = _CATALYSTS[catalyst]
    except KeyError:
        raise InvalidInputError(
            "catalyst",
            f"{catalyst} is not one of activated_charcoal, hydrous_ferric_oxide or "
            "paramagnetic_oxide; the class's no-catalyst family answers an infinite "
            "time and is not published",
        ) from None
    exponent = activation_temperature * (1.0 / temperature - 1.0 / REFERENCE_CONVERSION_TEMPERATURE)
    return max(
        MIN_CONVERSION_TIME,
        min(MAX_CONVERSION_TIME, reference_time * math.exp(exponent)),
    )
