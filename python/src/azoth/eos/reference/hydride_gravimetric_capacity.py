"""``eos.hydride_gravimetric_capacity`` - the hydrogen mass fraction of a solid hydride.

Spec: ``specs/calcs/eos/hydride_gravimetric_capacity.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrideGravimetricCapacityResult
from azoth.core.units import Q, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydride_screening import (
    HYDROGEN_ATOM_MOLAR_MASS,
    positive_count,
)

CALC_ID = "eos.hydride_gravimetric_capacity"


def hydride_gravimetric_capacity(
    host_molar_mass: Q, hydrogen_atoms_per_formula: float
) -> HydrideGravimetricCapacityResult:
    """The hydrogen mass fraction of a fully hydrogenated solid hydride.

    Raises:
        OutOfRangeError: on a non-positive host molar mass or hydrogen count.
        InvalidInputError: on a non-integral hydrogen count.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "host_molar_mass": input_to_si(spec, "host_molar_mass", host_molar_mass),
        "hydrogen_atoms_per_formula": hydrogen_atoms_per_formula,
    }
    apply_checks(checks.on_input, values.get, warnings)

    atoms = positive_count("hydrogen_atoms_per_formula", hydrogen_atoms_per_formula)
    hydrogen_mass = atoms * HYDROGEN_ATOM_MOLAR_MASS
    hydrogen_mass_fraction = hydrogen_mass / (values["host_molar_mass"] + hydrogen_mass)

    return HydrideGravimetricCapacityResult(
        hydrogen_mass_fraction=hydrogen_mass_fraction,
        warnings=tuple(warnings),
    )
