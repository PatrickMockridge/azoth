"""``eos.mineral_h2s_buffer`` - the H2S fugacity a catalogued mineral assemblage fixes.

Spec: ``specs/calcs/eos/mineral_h2s_buffer.toml``. Six keys are
``MineralH2SBuffers.all()``; the seventh, ``siderite-magnetite``, is the class's
standalone factory outside that catalogue and carries no H2S. The reaction arithmetic is
``_mineral_thermo``.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import MineralH2sBufferResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _mineral_thermo as table

CALC_ID = "eos.mineral_h2s_buffer"

TARGET = "H2S"

GAS_INPUT = {"methane": "fugacity_methane", "CO2": "fugacity_co2"}

ACTIVITY_INPUT = {
    "water": "activity_water",
    "siderite": "activity_siderite",
    "pyrite": "activity_pyrite",
    "troilite": "activity_troilite",
    "magnetite": "activity_magnetite",
    "calcite": "activity_calcite",
    "anhydrite": "activity_anhydrite",
}


def mineral_h2s_buffer(
    buffer: str,
    T: Q,
    P: Q,
    fugacity_methane: Q | None = None,
    fugacity_co2: Q | None = None,
    activity_water: float | None = None,
    activity_siderite: float | None = None,
    activity_pyrite: float | None = None,
    activity_troilite: float | None = None,
    activity_magnetite: float | None = None,
    activity_calcite: float | None = None,
    activity_anhydrite: float | None = None,
) -> MineralH2sBufferResult:
    """One catalogue reaction's buffered H2S fugacity.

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
        "activity_troilite": activity_troilite if activity_troilite is not None else 1.0,
        "activity_magnetite": activity_magnetite if activity_magnetite is not None else 1.0,
        "activity_calcite": activity_calcite if activity_calcite is not None else 1.0,
        "activity_anhydrite": activity_anhydrite if activity_anhydrite is not None else 1.0,
    }
    apply_checks(checks.on_input, values.get, warnings)

    reaction_row = table.reaction(table.H2S_REACTIONS, buffer)
    if reaction_row is None:
        raise InvalidInputError("buffer", f"{buffer} is not a catalogued buffer")
    temperature = values["T"]
    pressure_bar = values["P"] / 1.0e5

    supplied_si = {
        "methane": None
        if fugacity_methane is None
        else input_to_si(spec, "fugacity_methane", fugacity_methane),
        "CO2": None if fugacity_co2 is None else input_to_si(spec, "fugacity_co2", fugacity_co2),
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
        ("troilite", activity_troilite),
        ("magnetite", activity_magnetite),
        ("calcite", activity_calcite),
        ("anhydrite", activity_anhydrite),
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
    # `siderite-magnetite` is the one key whose reaction carries no H2S; its quotient is
    # the boundary the reservoir H2S estimator reads, and the H2S outputs are absent.
    target_component = table.component(reaction_row, TARGET)
    target_species = table.species(TARGET)
    carries_target = (
        target_component is not None
        and target_species is not None
        and target_species.phase == "ideal_gas"
    )
    ln_fugacity: float | None = None
    enthalpy_per_mole_h2s: float | None = None
    fugacity: float | None = None
    if carries_target:
        ln_fugacity = table.ln_equilibrium_gas_fugacity(
            reaction_row,
            TARGET,
            tuple(other_fugacities),
            tuple(activities),
            temperature,
            pressure_bar,
        )
        if ln_fugacity is None:
            raise InvalidInputError(
                "buffer",
                "the catalogue reaction carries H2S but no positive fugacity for its other gases",
            )
        enthalpy_per_mole_h2s = table.enthalpy_per_mole(reaction_row, TARGET, temperature)
        if enthalpy_per_mole_h2s is None:
            raise InvalidInputError("buffer", "the reaction does not carry H2S")
        fugacity = math.exp(ln_fugacity)

    if not all(
        math.isfinite(value)
        for value in (
            ln_k,
            standard_gibbs_energy,
            standard_enthalpy,
            standard_entropy,
            *(value for value in (ln_fugacity, fugacity) if value is not None),
        )
    ):
        raise InvalidInputError("buffer", "the buffer arithmetic produced a non-finite value")

    apply_checks(checks.derived, lambda _name: None, warnings)

    return MineralH2sBufferResult(
        ln_k=ln_k,
        log10_k=log10_k,
        log10_k_uncertainty=log10_k_uncertainty,
        standard_gibbs_energy=from_si(standard_gibbs_energy, "J/mol"),
        standard_enthalpy=from_si(standard_enthalpy, "J/mol"),
        standard_entropy=from_si(standard_entropy, "J/(mol*K)"),
        condensed_pressure_correction=condensed_pressure_correction,
        ln_fugacity_quotient=ln_fugacity_quotient,
        ln_fugacity=ln_fugacity,
        fugacity=from_si(fugacity * 1.0e5, "bar") if fugacity is not None else None,
        enthalpy_per_mole_h2s=(
            from_si(enthalpy_per_mole_h2s, "J/mol") if enthalpy_per_mole_h2s is not None else None
        ),
        gas_mole_change=table.gas_mole_change(reaction_row),
        within_data_range=table.reaction_within_data_range(reaction_row, temperature),
        metastable_liquid_reference=table.reaction_uses_metastable_liquid(
            reaction_row, temperature
        ),
        uncertainty_complete=not table.species_without_uncertainty(reaction_row),
        warnings=tuple(warnings),
    )
