"""``eos.mineral_mercury_buffer`` - the mercury fugacity a catalogued assemblage allows.

Spec: ``specs/calcs/eos/mineral_mercury_buffer.toml``. The seven keys are
``MineralMercuryBuffers.all()``; the reaction arithmetic is ``_mineral_thermo``.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MineralMercuryBufferResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _mineral_thermo as table

CALC_ID = "eos.mineral_mercury_buffer"

TARGET = "mercury"

GAS_INPUT = {
    "methane": "fugacity_methane",
    "CO2": "fugacity_co2",
    "H2S": "fugacity_h2s",
    "hydrogen": "fugacity_hydrogen",
}

ACTIVITY_INPUT = {
    "water": "activity_water",
    "siderite": "activity_siderite",
    "pyrite": "activity_pyrite",
    "cinnabar": "activity_cinnabar",
    "metacinnabar": "activity_metacinnabar",
    "liquid mercury": "activity_liquid_mercury",
}


def mineral_mercury_buffer(
    buffer: str,
    T: Q,
    P: Q,
    fugacity_methane: Q | None = None,
    fugacity_co2: Q | None = None,
    fugacity_h2s: Q | None = None,
    fugacity_hydrogen: Q | None = None,
    activity_water: float | None = None,
    activity_siderite: float | None = None,
    activity_pyrite: float | None = None,
    activity_cinnabar: float | None = None,
    activity_metacinnabar: float | None = None,
    activity_liquid_mercury: float | None = None,
) -> MineralMercuryBufferResult:
    """One catalogue reaction's allowed mercury fugacity.

    Raises:
        InvalidInputError: on an unknown buffer key, a missing or non-positive fugacity
            for a gas the reaction carries, an activity for a species it does not
            contain, or a non-finite result.
        OutOfRangeError: on a non-positive temperature or pressure, or a non-positive
            activity.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
        "activity_water": activity_water if activity_water is not None else 1.0,
        "activity_siderite": activity_siderite if activity_siderite is not None else 1.0,
        "activity_pyrite": activity_pyrite if activity_pyrite is not None else 1.0,
        "activity_cinnabar": activity_cinnabar if activity_cinnabar is not None else 1.0,
        "activity_metacinnabar": (
            activity_metacinnabar if activity_metacinnabar is not None else 1.0
        ),
        "activity_liquid_mercury": (
            activity_liquid_mercury if activity_liquid_mercury is not None else 1.0
        ),
    }
    apply_checks(checks.on_input, values.get, warnings)

    reaction_row = table.reaction(table.HG_REACTIONS, buffer)
    if reaction_row is None:
        raise InvalidInputError(
            "buffer", f"{buffer} is not one of the seven catalogued mercury buffers"
        )
    temperature = values["T"]
    pressure_bar = values["P"] / 1.0e5

    supplied_si = {
        "methane": (
            None
            if fugacity_methane is None
            else input_to_si(spec, "fugacity_methane", fugacity_methane)
        ),
        "CO2": (None if fugacity_co2 is None else input_to_si(spec, "fugacity_co2", fugacity_co2)),
        "H2S": (None if fugacity_h2s is None else input_to_si(spec, "fugacity_h2s", fugacity_h2s)),
        "hydrogen": (
            None
            if fugacity_hydrogen is None
            else input_to_si(spec, "fugacity_hydrogen", fugacity_hydrogen)
        ),
    }
    other_fugacities: list[tuple[str, float]] = []
    for name, _ in reaction_row.components:
        species = table.species(name)
        # claim-ok: test_python_and_rust_agree
        assert species is not None
        if species.phase != "ideal_gas" or name == TARGET:
            continue
        field = GAS_INPUT.get(name)
        if field is None:
            raise InvalidInputError(
                "buffer", f"the catalogue carries a gas the calculation cannot name: {name}"
            )
        value_si = supplied_si.get(name)
        if value_si is None:
            raise InvalidInputError(
                field,
                f"the selected buffer carries {name}; a positive fugacity is required",
            )
        value_bar = value_si / 1.0e5
        if not math.isfinite(value_bar) or value_bar <= 0.0:
            raise InvalidInputError(field, "a gas fugacity must be finite and positive")
        other_fugacities.append((name, value_bar))

    supplied_activities = (
        ("water", activity_water),
        ("siderite", activity_siderite),
        ("pyrite", activity_pyrite),
        ("cinnabar", activity_cinnabar),
        ("metacinnabar", activity_metacinnabar),
        ("liquid mercury", activity_liquid_mercury),
    )
    activities: list[tuple[str, float]] = []
    for name, value in supplied_activities:
        if value is None:
            continue
        component = table.component(reaction_row, name)
        species = table.species(name)
        carried = component is not None and species is not None and species.phase != "ideal_gas"
        if not carried:
            raise InvalidInputError(
                ACTIVITY_INPUT[name], f"the selected buffer does not contain {name}"
            )
        activities.append((name, value))

    ln_k = table.ln_k(reaction_row, temperature)
    log10_k = table.log10_k(reaction_row, temperature)
    log10_k_uncertainty = table.log10_k_uncertainty(reaction_row, temperature)
    standard_gibbs_energy = table.standard_gibbs_energy_of_reaction(reaction_row, temperature)
    standard_enthalpy = table.standard_enthalpy_of_reaction(reaction_row, temperature)
    standard_entropy = table.standard_entropy_of_reaction(reaction_row, temperature)
    condensed_pressure_correction = table.condensed_pressure_correction(
        reaction_row, temperature, pressure_bar
    )
    ln_fugacity_quotient = table.ln_equilibrium_gas_fugacity_quotient(
        reaction_row, tuple(activities), temperature, pressure_bar
    )
    ln_fugacity = table.ln_equilibrium_gas_fugacity(
        reaction_row,
        TARGET,
        tuple(other_fugacities),
        tuple(activities),
        temperature,
        pressure_bar,
    )
    if ln_fugacity is None:
        raise InvalidInputError("buffer", "the catalogue reaction does not carry mercury as a gas")
    enthalpy_per_mole_mercury = table.enthalpy_per_mole(reaction_row, TARGET, temperature)
    if enthalpy_per_mole_mercury is None:
        raise InvalidInputError("buffer", "the reaction does not carry mercury")
    fugacity = math.exp(ln_fugacity)
    vapour_pressure = table.mercury_vapour_pressure(temperature)

    if not all(
        math.isfinite(value)
        for value in (
            ln_k,
            ln_fugacity,
            fugacity,
            vapour_pressure,
            standard_gibbs_energy,
            standard_enthalpy,
            standard_entropy,
        )
    ):
        raise InvalidInputError("buffer", "the buffer arithmetic produced a non-finite value")

    apply_checks(checks.derived, lambda _name: None, warnings)

    return MineralMercuryBufferResult(
        ln_k=ln_k,
        log10_k=log10_k,
        log10_k_uncertainty=log10_k_uncertainty,
        standard_gibbs_energy=from_si(standard_gibbs_energy, "J/mol"),
        standard_enthalpy=from_si(standard_enthalpy, "J/mol"),
        standard_entropy=from_si(standard_entropy, "J/(mol*K)"),
        condensed_pressure_correction=condensed_pressure_correction,
        ln_fugacity_quotient=ln_fugacity_quotient,
        ln_fugacity=ln_fugacity,
        fugacity=from_si(fugacity * 1.0e5, "bar"),
        enthalpy_per_mole_mercury=from_si(enthalpy_per_mole_mercury, "J/mol"),
        mercury_vapour_pressure=from_si(vapour_pressure * 1.0e5, "bar"),
        gas_mole_change=table.gas_mole_change(reaction_row),
        within_data_range=table.reaction_within_data_range(reaction_row, temperature),
        metastable_liquid_reference=table.reaction_uses_metastable_liquid(
            reaction_row, temperature
        ),
        uncertainty_complete=not table.species_without_uncertainty(reaction_row),
        warnings=tuple(warnings),
    )
