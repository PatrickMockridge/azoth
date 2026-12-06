"""``eos.hydride_volumetric_capacity`` - the crystallographic hydrogen mass density.

Spec: ``specs/calcs/eos/hydride_volumetric_capacity.toml``.
"""

from __future__ import annotations

from azoth._registry_gen import spec as _spec_for
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import HydrideVolumetricCapacityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._hydride_screening import (
    AVOGADRO,
    HYDROGEN_ATOM_MOLAR_MASS,
    positive_count,
)

CALC_ID = "eos.hydride_volumetric_capacity"


def hydride_volumetric_capacity(
    hydrogen_atoms_per_formula: float,
    formula_units_per_cell: float,
    cell_volume: Q,
) -> HydrideVolumetricCapacityResult:
    """The ideal volumetric hydrogen capacity of a solid hydride.

    Raises:
        OutOfRangeError: on a non-positive count or cell volume.
        InvalidInputError: on a non-integral count.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "hydrogen_atoms_per_formula": hydrogen_atoms_per_formula,
        "formula_units_per_cell": formula_units_per_cell,
        "cell_volume": input_to_si(spec, "cell_volume", cell_volume),
    }
    apply_checks(checks.on_input, values.get, warnings)

    atoms = positive_count("hydrogen_atoms_per_formula", hydrogen_atoms_per_formula)
    units = positive_count("formula_units_per_cell", formula_units_per_cell)
    hydrogen_density = atoms * units * HYDROGEN_ATOM_MOLAR_MASS / AVOGADRO / values["cell_volume"]

    return HydrideVolumetricCapacityResult(
        hydrogen_density=from_si(hydrogen_density, "kg/m**3"),
        warnings=tuple(warnings),
    )
