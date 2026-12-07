"""``eos.standard_state_species`` - one row of the standard-state thermochemistry table.

Spec: ``specs/calcs/eos/standard_state_species.toml``. The fifteen rows are the
``StandardStateSpecies`` factories, carried by ``_mineral_thermo``.

This is the pure-Python reference: a second, independent expression of the same
physics as the Rust kernel, held to it by ``test_cross_impl.py``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import StandardStateSpeciesResult
from azoth.core.result_base import SpeciesPhase, SpeciesPressureModel
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference import _mineral_thermo as table

CALC_ID = "eos.standard_state_species"


def standard_state_species(species: str, T: Q, P: Q) -> StandardStateSpeciesResult:
    """The standard-state thermochemistry of one species at a temperature and pressure.

    Raises:
        InvalidInputError: on an unknown species or a non-finite result.
        OutOfRangeError: on a non-positive temperature or pressure.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "T": input_to_si(spec, "T", T),
        "P": input_to_si(spec, "P", P),
    }
    apply_checks(checks.on_input, values.get, warnings)

    row = table.species(species)
    if row is None:
        raise InvalidInputError(
            "species", f"{species} is not one of the fifteen standard-state rows"
        )

    temperature = values["T"]
    pressure_bar = values["P"] / 1.0e5
    heat_capacity = table.heat_capacity(row, temperature)
    enthalpy_change = table.enthalpy_change(row, temperature)
    entropy = table.entropy(row, temperature)
    apparent_gibbs_energy = table.apparent_gibbs_energy(row, temperature)
    pressure_integral = table.pressure_integral(row, temperature, pressure_bar)
    entropy_298 = table.entropy_298(row)

    if not all(
        math.isfinite(value)
        for value in (
            heat_capacity,
            enthalpy_change,
            entropy,
            apparent_gibbs_energy,
            pressure_integral,
            entropy_298,
        )
    ):
        raise InvalidInputError("T", "the standard-state functions produced a non-finite value")

    apply_checks(checks.derived, lambda _name: None, warnings)

    return StandardStateSpeciesResult(
        heat_capacity=from_si(heat_capacity, "J/(mol*K)"),
        enthalpy_change=from_si(enthalpy_change, "J/mol"),
        entropy=from_si(entropy, "J/(mol*K)"),
        apparent_gibbs_energy=from_si(apparent_gibbs_energy, "J/mol"),
        pressure_integral=from_si(pressure_integral, "J/mol"),
        formation_enthalpy_298=from_si(row.formation_enthalpy_298, "J/mol"),
        entropy_298=from_si(entropy_298, "J/(mol*K)"),
        formation_enthalpy_uncertainty=(
            None
            if row.formation_enthalpy_uncertainty is None
            else from_si(row.formation_enthalpy_uncertainty, "J/mol")
        ),
        entropy_uncertainty=(
            None
            if row.entropy_uncertainty is None
            else from_si(row.entropy_uncertainty, "J/(mol*K)")
        ),
        minimum_temperature=from_si(table.minimum_temperature(row), "K"),
        maximum_temperature=from_si(table.maximum_temperature(row), "K"),
        within_data_range=table.is_within_data_range(row, temperature),
        metastable_liquid_reference=table.uses_metastable_liquid_reference(row, temperature),
        reference_phase=SpeciesPhase(row.phase),
        pressure_model=SpeciesPressureModel(row.pressure_model),
        source=row.source,
        warnings=tuple(warnings),
    )
