"""``characterization.refinery_viscosity_blend`` - a refinery mass blend's Refutas viscosity.

Spec: ``specs/models/characterization/refinery_viscosity_blend.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_viscosity_blend.rs`` line for line.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    kinematic_viscosity,
    normalised_masses,
    viscosity_blending_number,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefinerySourceBlendingNumber, RefineryViscosityBlendResult
from azoth.core.units import from_si, input_records_to_si, input_to_si

MODEL_ID = "characterization.refinery_viscosity_blend"


def refinery_viscosity_blend(
    sources: Sequence[Mapping[str, Any]],
    temperature: Any,
) -> RefineryViscosityBlendResult:
    """A refinery mass blend's Refutas kinematic viscosity.

    ``sources`` is one mapping per source, keyed by ``mass`` and ``kinematic_viscosity``;
    ``temperature`` is the common temperature at which every source viscosity was resolved.

    Raises:
        InvalidInputError: for an empty blend, a negative mass, a non-positive total, a
            non-finite temperature, a missing viscosity on a positive-mass source, or a
            viscosity outside the Refutas domain.
    """
    spec = _models_gen.model(MODEL_ID)
    temperature_si = input_to_si(spec, "temperature", temperature)
    if not math.isfinite(temperature_si):
        raise InvalidInputError("temperature", "the common viscosity temperature must be finite")
    rows: list[dict[str, Any]] = input_records_to_si(spec, "sources", sources)
    masses = [float(row["mass"]) for row in rows]
    _, weights = normalised_masses(masses)

    source_numbers: list[RefinerySourceBlendingNumber] = []
    blend_number = 0.0
    minimum = float("inf")
    maximum = float("-inf")
    for index, (weight, row) in enumerate(zip(weights, rows, strict=True)):
        viscosity = row["kinematic_viscosity"]
        if not weight > 0.0:
            source_numbers.append(
                RefinerySourceBlendingNumber(source_index=float(index), blending_number=None)
            )
            continue
        if viscosity is None:
            raise InvalidInputError(
                f"sources[{index}].kinematic_viscosity",
                "a positive-mass source needs its kinematic viscosity",
            )
        number = viscosity_blending_number(float(viscosity))
        source_numbers.append(
            RefinerySourceBlendingNumber(source_index=float(index), blending_number=number)
        )
        blend_number += weight * number
        minimum = min(minimum, number)
        maximum = max(maximum, number)

    if not math.isfinite(blend_number):
        raise InvalidInputError(
            "viscosity_blending_number",
            "the blend viscosity number must be finite and bounded",
        )
    blend_number = max(minimum, min(maximum, blend_number))
    viscosity = kinematic_viscosity(blend_number)

    return RefineryViscosityBlendResult(
        mass_fraction=tuple(weights),
        source_blending_numbers=tuple(source_numbers),
        viscosity_blending_number=blend_number,
        kinematic_viscosity=from_si(viscosity, "m**2/s"),
        warnings=(),
    )
