"""``characterization.refinery_assay_blend`` - a refinery mass blend's gravity and qualities.

Spec: ``specs/models/characterization/refinery_assay_blend.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_assay_blend.rs`` line for line.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    WATER_DENSITY_60F_KG_M3,
    api_gravity,
    blend_specific_gravity,
    normalised_masses,
    require_mass_fraction,
    require_positive,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryAssayBlendResult
from azoth.core.units import from_si, input_records_to_si

MODEL_ID = "characterization.refinery_assay_blend"


def refinery_assay_blend(
    sources: Sequence[Mapping[str, Any]],
) -> RefineryAssayBlendResult:
    """A refinery mass blend's ideal-additive-volume gravity and linear qualities.

    ``sources`` is one mapping per source, keyed by ``mass``, ``specific_gravity``,
    ``sulfur_mass_fraction`` and ``nitrogen_mass_fraction`` - each in the unit its spec field
    declares.

    Raises:
        InvalidInputError: for an empty blend, a negative mass, a non-positive total, a missing
            positive gravity, a quality outside ``[0,1]``, or one quality stated without its pair.
    """
    spec = _models_gen.model(MODEL_ID)
    rows: list[dict[str, Any]] = input_records_to_si(spec, "sources", sources)

    masses = [float(row["mass"]) for row in rows]
    _, weights = normalised_masses(masses)
    gravities = [
        None if row["specific_gravity"] is None else float(row["specific_gravity"]) for row in rows
    ]
    specific_gravity = blend_specific_gravity(weights, gravities)

    qualities_available = True
    sulfur_total = 0.0
    nitrogen_total = 0.0
    for index, (weight, row) in enumerate(zip(weights, rows, strict=True)):
        if not weight > 0.0:
            continue
        sulfur = row["sulfur_mass_fraction"]
        nitrogen = row["nitrogen_mass_fraction"]
        if sulfur is None and nitrogen is None:
            qualities_available = False
            continue
        if sulfur is None or nitrogen is None:
            raise InvalidInputError(
                f"sources[{index}]", "sulfur and nitrogen must be stated together"
            )
        sulfur = float(sulfur)
        nitrogen = float(nitrogen)
        require_mass_fraction(sulfur, f"sources[{index}].sulfur_mass_fraction")
        require_mass_fraction(nitrogen, f"sources[{index}].nitrogen_mass_fraction")
        sulfur_total += weight * sulfur
        nitrogen_total += weight * nitrogen

    sulfur_out: float | None = None
    nitrogen_out: float | None = None
    if qualities_available:
        require_mass_fraction(sulfur_total, "sulfur_mass_fraction")
        require_mass_fraction(nitrogen_total, "nitrogen_mass_fraction")
        sulfur_out = sulfur_total
        nitrogen_out = nitrogen_total

    api = api_gravity(specific_gravity)
    if api != api or api in (float("inf"), float("-inf")):
        raise InvalidInputError("api_gravity", f"the blend API gravity is {api}")
    require_positive(specific_gravity * WATER_DENSITY_60F_KG_M3, "density")

    return RefineryAssayBlendResult(
        mass_fraction=tuple(weights),
        specific_gravity=specific_gravity,
        api_gravity=api,
        density=from_si(specific_gravity * WATER_DENSITY_60F_KG_M3, "kg/m**3"),
        qualities_available=qualities_available,
        sulfur_mass_fraction=sulfur_out,
        nitrogen_mass_fraction=nitrogen_out,
        sulfur_mass_percent=None if sulfur_out is None else 100.0 * sulfur_out,
        nitrogen_mass_percent=None if nitrogen_out is None else 100.0 * nitrogen_out,
        warnings=(),
    )
