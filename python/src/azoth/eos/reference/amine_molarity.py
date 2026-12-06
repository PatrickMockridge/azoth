"""``eos.amine_molarity`` - the molarity of an aqueous amine solution.

Spec: ``specs/calcs/eos/amine_molarity.toml``.
"""

from __future__ import annotations

import math

from azoth._registry_gen import spec as _spec_for
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import AmineMolarityResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.eos.reference._amine_absorption import molarity

CALC_ID = "eos.amine_molarity"


def amine_molarity(amine_mass_fraction: float, amine_molar_mass: Q) -> AmineMolarityResult:
    """The amine molarity of an aqueous solution, by the class's density estimate.

    Raises:
        OutOfRangeError: on a non-positive molar mass.
        InvalidInputError: on a non-finite fraction or molar mass.
    """
    spec = _spec_for(CALC_ID)
    checks = checks_for(spec)
    warnings: list[Warning] = []

    values = {
        "amine_mass_fraction": amine_mass_fraction,
        "amine_molar_mass": input_to_si(spec, "amine_molar_mass", amine_molar_mass),
    }
    apply_checks(checks.on_input, values.get, warnings)

    if not math.isfinite(values["amine_mass_fraction"]):
        raise InvalidInputError(
            "amine_mass_fraction", "the class requires a finite amine mass fraction"
        )
    if not math.isfinite(values["amine_molar_mass"]) or values["amine_molar_mass"] <= 0.0:
        raise InvalidInputError(
            "amine_molar_mass",
            "the class divides by the molar mass; it must be finite and positive",
        )

    value = molarity(values["amine_mass_fraction"], values["amine_molar_mass"])
    if not math.isfinite(value):
        raise InvalidInputError(
            "amine_molar_mass", "the density estimate produced a non-finite molarity"
        )

    return AmineMolarityResult(
        molarity=from_si(value, "mol/m**3"),
        warnings=tuple(warnings),
    )
