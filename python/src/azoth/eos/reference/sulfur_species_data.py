"""``eos.sulfur_species_data`` - one S2-S8 row of the NIST-JANAF table.

Spec: ``specs/calcs/eos/sulfur_species_data.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import SulfurSpeciesDataResult
from azoth.core.units import from_si
from azoth.core.warnings import Warning
from azoth.eos.reference._sulfur_data import SPECIES

CALC_ID = "eos.sulfur_species_data"

_ATOM_COUNTS = {"s2": 2, "s3": 3, "s4": 4, "s5": 5, "s6": 6, "s7": 7, "s8": 8}


def sulfur_species_data(allotrope: str) -> SulfurSpeciesDataResult:
    """The reference data of one sulfur allotrope.

    Raises:
        InvalidInputError: on an allotrope name other than ``s2`` through ``s8``.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []
    apply_checks(checks.on_input, lambda _name: None, warnings)

    try:
        atoms = _ATOM_COUNTS[allotrope]
    except KeyError:
        raise InvalidInputError(
            "allotrope",
            f"{allotrope} is not one of s2, s3, s4, s5, s6, s7 or s8",
        ) from None
    _, enthalpy_298, entropy_298, heat_capacity = SPECIES[atoms - 2]

    return SulfurSpeciesDataResult(
        enthalpy_298=from_si(enthalpy_298, "J/mol"),
        entropy_298=from_si(entropy_298, "J/(mol*K)"),
        reference_heat_capacity=from_si(heat_capacity, "J/(mol*K)"),
        warnings=tuple(warnings),
    )
