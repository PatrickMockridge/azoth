"""The standard-state species table and the mineral-buffer reaction catalogue.

Data: ``StandardStateSpecies``'s fifteen factories and the ``all()`` catalogs of
``MineralH2SBuffers`` and ``MineralMercuryBuffers`` at pin ``588eeac``, plus
``MineralH2SBuffers.sideriteMagnetite``, which that catalogue excludes. The functions
reproduce the class arithmetic; the calculators that float a fluid are not here.

Specs: ``specs/calcs/eos/standard_state_species.toml``,
``specs/calcs/eos/mineral_h2s_buffer.toml``,
``specs/calcs/eos/mineral_mercury_buffer.toml``.

This module is the pure-Python mirror of ``crates/azoth-eos/src/mineral_thermo.rs``:
the same table and the same operation order, held to the Rust kernel by
``test_cross_impl.py``.
"""

from __future__ import annotations

import math
from dataclasses import dataclass

from azoth.eos.reference.water_phase import liquid_gibbs_derivative

REFERENCE_TEMPERATURE = 298.15
STANDARD_PRESSURE = 1.0
WATER_MOLAR_MASS = 0.018015268
DATA_RANGE_SLACK = 0.5
GAS_CONSTANT = 8.3144621
ELEMENT_TOLERANCE = 1.0e-9


@dataclass(frozen=True)
class Species:
    """One row of the standard-state table."""

    name: str
    phase: str
    elements: tuple[tuple[str, float], ...]
    formation_enthalpy_298: float
    entropy_298: float | None
    cp_form: str
    coefficients: tuple[tuple[float, ...], ...]
    min_temperatures: tuple[float, ...]
    max_temperatures: tuple[float, ...]
    pressure_model: str
    molar_volume: float
    formation_enthalpy_uncertainty: float | None
    entropy_uncertainty: float | None
    source: str


@dataclass(frozen=True)
class Reaction:
    """One catalogued reaction."""

    key: str
    name: str
    components: tuple[tuple[str, float], ...]


def _shomate(
    name: str,
    phase: str,
    elements: tuple[tuple[str, float], ...],
    rows: tuple[tuple[float, ...], ...],
    min_temperatures: tuple[float, ...],
    max_temperatures: tuple[float, ...],
    pressure_model: str,
    molar_volume: float,
    source: str,
) -> Species:
    return Species(
        name=name,
        phase=phase,
        elements=elements,
        formation_enthalpy_298=rows[0][7] * 1000.0,
        entropy_298=None,
        cp_form="shomate",
        coefficients=rows,
        min_temperatures=min_temperatures,
        max_temperatures=max_temperatures,
        pressure_model=pressure_model,
        molar_volume=molar_volume,
        formation_enthalpy_uncertainty=None,
        entropy_uncertainty=None,
        source=source,
    )


def _robie(
    name: str,
    phase: str,
    elements: tuple[tuple[str, float], ...],
    formation_enthalpy_298: float,
    entropy_298: float,
    coefficients: tuple[float, ...],
    min_temperature: float,
    max_temperature: float,
    pressure_model: str,
    molar_volume: float,
    formation_enthalpy_uncertainty: float,
    entropy_uncertainty: float,
    source: str,
) -> Species:
    return Species(
        name=name,
        phase=phase,
        elements=elements,
        formation_enthalpy_298=formation_enthalpy_298,
        entropy_298=entropy_298,
        cp_form="robie_hemingway",
        coefficients=(coefficients,),
        min_temperatures=(min_temperature,),
        max_temperatures=(max_temperature,),
        pressure_model=pressure_model,
        molar_volume=molar_volume,
        formation_enthalpy_uncertainty=formation_enthalpy_uncertainty,
        entropy_uncertainty=entropy_uncertainty,
        source=source,
    )


SPECIES: tuple[Species, ...] = (
    _shomate(
        "troilite",
        "solid",
        (("Fe", 1.0), ("S", 1.0)),
        (
            (
                9240.570,
                -55016.80,
                121502.0,
                -93187.10,
                -99.35930,
                -1634.010,
                22510.20,
                -101.6710,
            ),
            (
                72.36830,
                -0.060653,
                0.120490,
                -0.079265,
                -0.000018,
                -122.1360,
                149.9740,
                -101.6710,
            ),
            (
                95.82780,
                -85.56150,
                48.72030,
                -0.000101,
                0.000071,
                -123.9460,
                205.1350,
                -101.6710,
            ),
        ),
        (298.0, 411.0, 598.0),
        (411.0, 598.0, 1463.0),
        "constant_volume",
        18.20e-6,
        "NIST-JANAF, Chase (1998), troilite phase; V from Robie and Hemingway (1995)",
    ),
    _robie(
        "siderite",
        "solid",
        (("Fe", 1.0), ("C", 1.0), ("O", 3.0)),
        -755.9e3,
        95.47,
        (257.4, -0.04620, 1.523e6, -3.082e3, 0.0),
        298.0,
        600.0,
        "constant_volume",
        29.38e-6,
        5.5e3,
        0.2,
        "Robie and Hemingway (1995), USGS Bulletin 2131, siderite",
    ),
    _shomate(
        "water",
        "liquid",
        (("H", 2.0), ("O", 1.0)),
        (
            (
                -203.6060,
                1523.290,
                -3196.413,
                2474.455,
                3.855326,
                -256.5478,
                -488.7163,
                -285.8304,
            ),
        ),
        (298.0,),
        (500.0,),
        "iapws_if97_liquid_water",
        0.0,
        "NIST-JANAF, Chase (1998), liquid; pressure from IAPWS-IF97",
    ),
    _shomate(
        "CO2",
        "ideal_gas",
        (("C", 1.0), ("O", 2.0)),
        (
            (
                24.99735,
                55.18696,
                -33.69137,
                7.948387,
                -0.136638,
                -403.6075,
                228.2431,
                -393.5224,
            ),
        ),
        (298.0,),
        (1200.0,),
        "ideal_gas",
        0.0,
        "NIST-JANAF, Chase (1998), ideal gas",
    ),
    _shomate(
        "H2S",
        "ideal_gas",
        (("H", 2.0), ("S", 1.0)),
        (
            (
                26.88412,
                18.67809,
                3.434203,
                -3.378702,
                0.135882,
                -28.91211,
                233.3747,
                -20.50202,
            ),
        ),
        (298.0,),
        (1400.0,),
        "ideal_gas",
        0.0,
        "NIST-JANAF, Chase (1998), ideal gas",
    ),
    _robie(
        "pyrite",
        "solid",
        (("Fe", 1.0), ("S", 2.0)),
        -171.5e3,
        52.9,
        (-20.32, 0.0503, -3.200e6, 1787.0, 0.0),
        298.15,
        1015.0,
        "constant_volume",
        23.94e-6,
        1.7e3,
        0.1,
        "Robie and Hemingway (1995), USGS Bulletin 2131, pyrite",
    ),
    _robie(
        "magnetite",
        "solid",
        (("Fe", 3.0), ("O", 4.0)),
        -1115.7e3,
        146.1,
        (2659.11, -2.5215, 2.0734e7, -36455.0, 0.0013677),
        298.15,
        800.0,
        "constant_volume",
        44.52e-6,
        2.1e3,
        0.4,
        "Robie and Hemingway (1995), USGS Bulletin 2131, magnetite",
    ),
    _robie(
        "calcite",
        "solid",
        (("Ca", 1.0), ("C", 1.0), ("O", 3.0)),
        -1207.4e3,
        91.7,
        (99.72, 0.02692, -2.158e6, 0.0, 0.0),
        298.15,
        1200.0,
        "constant_volume",
        36.93e-6,
        1.3e3,
        0.2,
        "Robie and Hemingway (1995), USGS Bulletin 2131, calcite",
    ),
    _robie(
        "anhydrite",
        "solid",
        (("Ca", 1.0), ("S", 1.0), ("O", 4.0)),
        -1434.4e3,
        107.4,
        (372.8, -0.1574, 1.695e6, -4330.8, 7.99e-5),
        298.15,
        1000.0,
        "constant_volume",
        46.01e-6,
        4.2e3,
        0.2,
        "Robie and Hemingway (1995), USGS Bulletin 2131, anhydrite",
    ),
    _shomate(
        "methane",
        "ideal_gas",
        (("C", 1.0), ("H", 4.0)),
        (
            (
                -0.703029,
                108.4773,
                -42.52157,
                5.862788,
                0.678565,
                -76.84376,
                158.7163,
                -74.87310,
            ),
        ),
        (298.0,),
        (1300.0,),
        "ideal_gas",
        0.0,
        "NIST-JANAF, Chase (1998), ideal gas",
    ),
    _shomate(
        "hydrogen",
        "ideal_gas",
        (("H", 2.0),),
        (
            (
                33.066178,
                -11.363417,
                11.432816,
                -2.772874,
                -0.158558,
                -9.980797,
                172.707974,
                0.0,
            ),
        ),
        (298.0,),
        (1000.0,),
        "ideal_gas",
        0.0,
        "NIST-JANAF, Chase (1998), ideal gas",
    ),
    _robie(
        "mercury",
        "ideal_gas",
        (("Hg", 1.0),),
        61.38e3,
        174.971,
        (20.786, 0.0, 0.0, 0.0, 0.0),
        298.15,
        1000.0,
        "ideal_gas",
        0.0,
        40.0,
        0.005,
        "CODATA key values, Cox, Wagman and Medvedev (1989), monatomic ideal gas",
    ),
    _robie(
        "liquid mercury",
        "liquid",
        (("Hg", 1.0),),
        0.0,
        75.90,
        (30.3841, -0.0114665, 0.0, 0.0, 1.01527e-5),
        298.15,
        630.0,
        "constant_volume",
        14.82e-6,
        0.0,
        0.12,
        "CODATA (1989) entropy; NIST-JANAF, Chase (1998), liquid heat capacity",
    ),
    _robie(
        "cinnabar",
        "solid",
        (("Hg", 1.0), ("S", 1.0)),
        -54.3e3,
        82.5,
        (43.76, 0.01556, 0.0, 0.0, 0.0),
        298.15,
        618.0,
        "constant_volume",
        28.42e-6,
        2.1e3,
        2.1,
        "Robie and Hemingway (1995), USGS Bulletin 2131, cinnabar; Cp from Mills (1974)",
    ),
    _robie(
        "metacinnabar",
        "solid",
        (("Hg", 1.0), ("S", 1.0)),
        -46.7e3,
        96.2,
        (43.76, 0.01556, 0.0, 0.0, 0.0),
        298.15,
        618.0,
        "constant_volume",
        30.17e-6,
        1.5e3,
        4.2,
        "Robie and Hemingway (1995), USGS Bulletin 2131, metacinnabar; Cp taken as cinnabar",
    ),
)

H2S_REACTIONS: tuple[Reaction, ...] = (
    Reaction(
        "pyrite-pyrrhotite",
        "4 FeS2 + CH4 + 2 H2O(l) = 4 FeS + 4 H2S + CO2",
        (
            ("pyrite", -4.0),
            ("methane", -1.0),
            ("water", -2.0),
            ("troilite", 4.0),
            ("H2S", 4.0),
            ("CO2", 1.0),
        ),
    ),
    Reaction(
        "pyrite-siderite",
        "4 FeS2 + CH4 + 3 CO2 + 6 H2O(l) = 4 FeCO3 + 8 H2S",
        (
            ("pyrite", -4.0),
            ("methane", -1.0),
            ("CO2", -3.0),
            ("water", -6.0),
            ("siderite", 4.0),
            ("H2S", 8.0),
        ),
    ),
    Reaction(
        "pyrite-magnetite",
        "6 FeS2 + CH4 + 10 H2O(l) = 2 Fe3O4 + 12 H2S + CO2",
        (
            ("pyrite", -6.0),
            ("methane", -1.0),
            ("water", -10.0),
            ("magnetite", 2.0),
            ("H2S", 12.0),
            ("CO2", 1.0),
        ),
    ),
    Reaction(
        "pyrrhotite-magnetite",
        "12 FeS + CO2 + 14 H2O(l) = 4 Fe3O4 + 12 H2S + CH4",
        (
            ("troilite", -12.0),
            ("CO2", -1.0),
            ("water", -14.0),
            ("magnetite", 4.0),
            ("H2S", 12.0),
            ("methane", 1.0),
        ),
    ),
    Reaction(
        "pyrrhotite-siderite",
        "FeS(troilite) + H2O(l) + CO2(g) = FeCO3(s) + H2S(g)",
        (
            ("troilite", -1.0),
            ("water", -1.0),
            ("CO2", -1.0),
            ("siderite", 1.0),
            ("H2S", 1.0),
        ),
    ),
    Reaction(
        "anhydrite-TSR",
        "CaSO4 + CH4 = CaCO3 + H2S + H2O(l)",
        (
            ("anhydrite", -1.0),
            ("methane", -1.0),
            ("calcite", 1.0),
            ("H2S", 1.0),
            ("water", 1.0),
        ),
    ),
    Reaction(
        "siderite-magnetite",
        "12 FeCO3 + 2 H2O(l) = 4 Fe3O4 + 11 CO2 + CH4",
        (
            ("siderite", -12.0),
            ("water", -2.0),
            ("magnetite", 4.0),
            ("CO2", 11.0),
            ("methane", 1.0),
        ),
    ),
)

HG_REACTIONS: tuple[Reaction, ...] = (
    Reaction("liquid-mercury", "Hg(l) = Hg(g)", (("liquid mercury", -1.0), ("mercury", 1.0))),
    Reaction(
        "cinnabar-hydrogen",
        "HgS(cinnabar) + H2 = Hg + H2S",
        (("cinnabar", -1.0), ("hydrogen", -1.0), ("mercury", 1.0), ("H2S", 1.0)),
    ),
    Reaction(
        "cinnabar-methane",
        "4 HgS(cinnabar) + CH4 + 2 H2O(l) = 4 Hg + 4 H2S + CO2",
        (
            ("cinnabar", -4.0),
            ("methane", -1.0),
            ("water", -2.0),
            ("mercury", 4.0),
            ("H2S", 4.0),
            ("CO2", 1.0),
        ),
    ),
    Reaction(
        "cinnabar-pyrite-siderite",
        "8 HgS(cinnabar) + 4 FeCO3 + CH4 = 8 Hg + 4 FeS2 + 5 CO2 + 2 H2O(l)",
        (
            ("cinnabar", -8.0),
            ("siderite", -4.0),
            ("methane", -1.0),
            ("mercury", 8.0),
            ("pyrite", 4.0),
            ("CO2", 5.0),
            ("water", 2.0),
        ),
    ),
    Reaction(
        "metacinnabar-hydrogen",
        "HgS(metacinnabar) + H2 = Hg + H2S",
        (("metacinnabar", -1.0), ("hydrogen", -1.0), ("mercury", 1.0), ("H2S", 1.0)),
    ),
    Reaction(
        "metacinnabar-methane",
        "4 HgS(metacinnabar) + CH4 + 2 H2O(l) = 4 Hg + 4 H2S + CO2",
        (
            ("metacinnabar", -4.0),
            ("methane", -1.0),
            ("water", -2.0),
            ("mercury", 4.0),
            ("H2S", 4.0),
            ("CO2", 1.0),
        ),
    ),
    Reaction(
        "metacinnabar-pyrite-siderite",
        "8 HgS(metacinnabar) + 4 FeCO3 + CH4 = 8 Hg + 4 FeS2 + 5 CO2 + 2 H2O(l)",
        (
            ("metacinnabar", -8.0),
            ("siderite", -4.0),
            ("methane", -1.0),
            ("mercury", 8.0),
            ("pyrite", 4.0),
            ("CO2", 5.0),
            ("water", 2.0),
        ),
    ),
)


def species(name: str) -> Species | None:
    """The species named ``name``, if the table carries it."""
    for candidate in SPECIES:
        if candidate.name == name:
            return candidate
    return None


def reaction(catalogue: tuple[Reaction, ...], key: str) -> Reaction | None:
    """The reaction named ``key`` in the given catalogue."""
    for candidate in catalogue:
        if candidate.key == key:
            return candidate
    return None


def component(reaction_row: Reaction, name: str) -> tuple[str, float] | None:
    """The component named ``name`` in a reaction."""
    for candidate in reaction_row.components:
        if candidate[0] == name:
            return candidate
    return None


def _species_of(name: str) -> Species:
    found = species(name)
    if found is None:
        raise KeyError(f"the catalogue names {name!r}, which the table does not carry")
    return found


def minimum_temperature(row: Species) -> float:
    return row.min_temperatures[0]


def maximum_temperature(row: Species) -> float:
    return row.max_temperatures[-1]


def _clamp_temperature(row: Species, temperature: float) -> float:
    lower = max(minimum_temperature(row), REFERENCE_TEMPERATURE)
    return min(max(temperature, lower), maximum_temperature(row))


def _segment_index(row: Species, temperature: float) -> int:
    for index, upper in enumerate(row.max_temperatures):
        if temperature <= upper:
            return index
    return len(row.max_temperatures) - 1


def _raw_heat_capacity(row: Species, temperature: float) -> float:
    if row.cp_form == "robie_hemingway":
        a = row.coefficients[0]
        return (
            a[0]
            + a[1] * temperature
            + a[2] / (temperature * temperature)
            + a[3] / math.sqrt(temperature)
            + a[4] * temperature * temperature
        )
    c = row.coefficients[_segment_index(row, temperature)]
    t = temperature / 1000.0
    return c[0] + c[1] * t + c[2] * t * t + c[3] * t * t * t + c[4] / (t * t)


def _shomate_enthalpy_change(row: Species, temperature: float) -> float:
    c = row.coefficients[_segment_index(row, temperature)]
    t = temperature / 1000.0
    return 1000.0 * (
        c[0] * t
        + c[1] * t * t / 2.0
        + c[2] * t * t * t / 3.0
        + c[3] * t * t * t * t / 4.0
        - c[4] / t
        + c[5]
        - c[7]
    )


def _shomate_entropy(row: Species, temperature: float) -> float:
    c = row.coefficients[_segment_index(row, temperature)]
    t = temperature / 1000.0
    return (
        c[0] * math.log(t)
        + c[1] * t
        + c[2] * t * t / 2.0
        + c[3] * t * t * t / 3.0
        - c[4] / (2.0 * t * t)
        + c[6]
    )


def _raw_enthalpy_change(row: Species, temperature: float) -> float:
    if row.cp_form == "robie_hemingway":
        a = row.coefficients[0]
        t0 = REFERENCE_TEMPERATURE
        return (
            a[0] * (temperature - t0)
            + a[1] / 2.0 * (temperature * temperature - t0 * t0)
            - a[2] * (1.0 / temperature - 1.0 / t0)
            + 2.0 * a[3] * (math.sqrt(temperature) - math.sqrt(t0))
            + a[4] / 3.0 * (temperature * temperature * temperature - t0 * t0 * t0)
        )
    return _shomate_enthalpy_change(row, temperature) - _shomate_enthalpy_change(
        row, REFERENCE_TEMPERATURE
    )


def _raw_entropy(row: Species, temperature: float) -> float:
    if row.cp_form == "robie_hemingway":
        a = row.coefficients[0]
        t0 = REFERENCE_TEMPERATURE
        # claim-ok: test_python_and_rust_agree
        assert row.entropy_298 is not None
        return (
            row.entropy_298
            + a[0] * math.log(temperature / t0)
            + a[1] * (temperature - t0)
            - a[2] / 2.0 * (1.0 / (temperature * temperature) - 1.0 / (t0 * t0))
            - 2.0 * a[3] * (1.0 / math.sqrt(temperature) - 1.0 / math.sqrt(t0))
            + a[4] / 2.0 * (temperature * temperature - t0 * t0)
        )
    return _shomate_entropy(row, temperature)


def entropy_298(row: Species) -> float:
    """``S(298.15)`` as the constructor stores it."""
    if row.entropy_298 is not None:
        return row.entropy_298
    return _shomate_entropy(row, REFERENCE_TEMPERATURE)


def heat_capacity(row: Species, temperature: float) -> float:
    return _raw_heat_capacity(row, _clamp_temperature(row, temperature))


def enthalpy_change(row: Species, temperature: float) -> float:
    clamped = _clamp_temperature(row, temperature)
    return _raw_enthalpy_change(row, clamped) + _raw_heat_capacity(row, clamped) * (
        temperature - clamped
    )


def entropy(row: Species, temperature: float) -> float:
    clamped = _clamp_temperature(row, temperature)
    return _raw_entropy(row, clamped) + _raw_heat_capacity(row, clamped) * math.log(
        temperature / clamped
    )


def apparent_gibbs_energy(row: Species, temperature: float) -> float:
    return (
        row.formation_enthalpy_298
        + enthalpy_change(row, temperature)
        - temperature * entropy(row, temperature)
    )


def pressure_integral(row: Species, temperature: float, pressure_bara: float) -> float:
    if row.pressure_model == "constant_volume":
        return row.molar_volume * (pressure_bara - STANDARD_PRESSURE) * 1.0e5
    if row.pressure_model == "iapws_if97_liquid_water":
        at_pressure = liquid_gibbs_derivative(pressure_bara / 10.0, temperature, 0, 0)
        at_reference = liquid_gibbs_derivative(STANDARD_PRESSURE / 10.0, temperature, 0, 0)
        return WATER_MOLAR_MASS * (at_pressure - at_reference)
    return 0.0


def is_within_data_range(row: Species, temperature: float) -> bool:
    return (
        minimum_temperature(row) - DATA_RANGE_SLACK
        <= temperature
        <= maximum_temperature(row) + DATA_RANGE_SLACK
    )


def uses_metastable_liquid_reference(row: Species, temperature: float) -> bool:
    if row.pressure_model != "iapws_if97_liquid_water":
        return False
    from azoth.eos.reference.water_phase import _saturation_temperature

    return temperature > _saturation_temperature(STANDARD_PRESSURE / 10.0)


def standard_gibbs_energy_of_reaction(reaction_row: Reaction, temperature: float) -> float:
    return sum(
        coefficient * apparent_gibbs_energy(_species_of(name), temperature)
        for name, coefficient in reaction_row.components
    )


def standard_enthalpy_of_reaction(reaction_row: Reaction, temperature: float) -> float:
    total = 0.0
    for name, coefficient in reaction_row.components:
        row = _species_of(name)
        total += coefficient * (row.formation_enthalpy_298 + enthalpy_change(row, temperature))
    return total


def standard_entropy_of_reaction(reaction_row: Reaction, temperature: float) -> float:
    return sum(
        coefficient * entropy(_species_of(name), temperature)
        for name, coefficient in reaction_row.components
    )


def ln_k(reaction_row: Reaction, temperature: float) -> float:
    return -standard_gibbs_energy_of_reaction(reaction_row, temperature) / (
        GAS_CONSTANT * temperature
    )


def log10_k(reaction_row: Reaction, temperature: float) -> float:
    return ln_k(reaction_row, temperature) / math.log(10.0)


def log10_k_uncertainty(reaction_row: Reaction, temperature: float) -> float:
    variance = 0.0
    for name, coefficient in reaction_row.components:
        row = _species_of(name)
        if row.formation_enthalpy_uncertainty is not None:
            variance += (coefficient * row.formation_enthalpy_uncertainty) ** 2
        if row.entropy_uncertainty is not None:
            variance += (coefficient * temperature * row.entropy_uncertainty) ** 2
    return math.sqrt(variance) / (GAS_CONSTANT * temperature * math.log(10.0))


def condensed_pressure_correction(
    reaction_row: Reaction, temperature: float, pressure_bara: float
) -> float:
    total = 0.0
    for name, coefficient in reaction_row.components:
        total += coefficient * pressure_integral(_species_of(name), temperature, pressure_bara)
    return -total / (GAS_CONSTANT * temperature)


def _activity(name: str, activities: tuple[tuple[str, float], ...]) -> float:
    for candidate, value in activities:
        if candidate == name:
            return value
    return 1.0


def ln_equilibrium_gas_fugacity_quotient(
    reaction_row: Reaction,
    activities: tuple[tuple[str, float], ...],
    temperature: float,
    pressure_bara: float,
) -> float:
    value = ln_k(reaction_row, temperature) + condensed_pressure_correction(
        reaction_row, temperature, pressure_bara
    )
    for name, coefficient in reaction_row.components:
        row = _species_of(name)
        if row.phase != "ideal_gas":
            value -= coefficient * math.log(_activity(name, activities))
    return value


def ln_equilibrium_gas_fugacity(
    reaction_row: Reaction,
    target: str,
    other_fugacities: tuple[tuple[str, float], ...],
    activities: tuple[tuple[str, float], ...],
    temperature: float,
    pressure_bara: float,
) -> float | None:
    target_component = component(reaction_row, target)
    if target_component is None:
        return None
    value = ln_equilibrium_gas_fugacity_quotient(
        reaction_row, activities, temperature, pressure_bara
    )
    for name, coefficient in reaction_row.components:
        row = _species_of(name)
        if row.phase != "ideal_gas" or name == target:
            continue
        fugacity = None
        for candidate, value_candidate in other_fugacities:
            if candidate == name:
                fugacity = value_candidate
                break
        if fugacity is None or not (fugacity > 0.0):
            return None
        value -= coefficient * math.log(fugacity)
    return value / target_component[1]


def enthalpy_per_mole(reaction_row: Reaction, target: str, temperature: float) -> float | None:
    target_component = component(reaction_row, target)
    if target_component is None:
        return None
    return standard_enthalpy_of_reaction(reaction_row, temperature) / target_component[1]


def gas_mole_change(reaction_row: Reaction) -> float:
    return sum(
        coefficient
        for name, coefficient in reaction_row.components
        if _species_of(name).phase == "ideal_gas"
    )


def species_without_uncertainty(reaction_row: Reaction) -> tuple[str, ...]:
    out = []
    for name, _ in reaction_row.components:
        row = _species_of(name)
        if row.formation_enthalpy_uncertainty is None or row.entropy_uncertainty is None:
            out.append(name)
    return tuple(out)


def reaction_within_data_range(reaction_row: Reaction, temperature: float) -> bool:
    return all(
        is_within_data_range(_species_of(name), temperature) for name, _ in reaction_row.components
    )


def reaction_uses_metastable_liquid(reaction_row: Reaction, temperature: float) -> bool:
    return any(
        uses_metastable_liquid_reference(_species_of(name), temperature)
        for name, _ in reaction_row.components
    )


def element_balance(reaction_row: Reaction) -> bool:
    totals: dict[str, float] = {}
    for name, coefficient in reaction_row.components:
        for element, count in _species_of(name).elements:
            totals[element] = totals.get(element, 0.0) + coefficient * count
    return all(abs(total) < ELEMENT_TOLERANCE for total in totals.values())


def mercury_vapour_pressure(temperature: float) -> float:
    liquid = reaction(HG_REACTIONS, "liquid-mercury")
    # claim-ok: test_python_and_rust_agree
    assert liquid is not None
    return math.exp(ln_k(liquid, temperature))
