"""Constants and guards shared by the five ``eos.hydride_*`` calculations.

One transcription of the solid-hydride screening class's constants, so the five
reference kernels do not restate them.
"""

from __future__ import annotations

import math

from azoth.core.errors import InvalidInputError

#: Avogadro's number, per mole.
AVOGADRO = 6.02214076e23
#: The hydrogen atom's molar mass, kg/mol (the class states 1.00794 g/mol).
HYDROGEN_ATOM_MOLAR_MASS = 1.00794e-3
#: The molar gas constant, J/(mol*K).
GAS_CONSTANT = 8.314462618
#: The class's 1-bar standard fugacity, in bar.
STANDARD_FUGACITY = 1.0


def positive_count(quantity: str, value: float) -> float:
    """Refuse a count that is not a positive integer.

    The class takes an ``int``; this takes a dimensionless quantity, so a fractional
    value has no reading in the source's signature and is refused rather than
    truncated. The spec's range check has already refused a non-positive value.
    """
    if not math.isfinite(value) or value < 1.0 or value != int(value):
        raise InvalidInputError(quantity, f"{value} is not a positive integer count")
    return value
