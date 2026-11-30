"""``characterization.refinery_blend_batch`` - a normalized recipe scaled to a batch receipt.

Spec: ``specs/models/characterization/refinery_blend_batch.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_blend_batch.rs`` line for line.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import (
    FRACTION_CLOSURE_TOLERANCE,
    WATER_DENSITY_60F_KG_M3,
    blend_specific_gravity,
    require_non_negative,
    require_positive,
    scalar_si,
)
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryBatchSourceReceipt, RefineryBlendBatchResult
from azoth.core.units import from_si, input_records_to_si, input_to_si

MODEL_ID = "characterization.refinery_blend_batch"


def refinery_blend_batch(
    total_mass: Any,
    sources: Sequence[Mapping[str, Any]],
    unit_cost_per_mass: Any = None,
) -> RefineryBlendBatchResult:
    """A normalized refinery recipe scaled to a batch receipt.

    ``sources`` is one mapping per source, keyed by ``mass_fraction`` and optionally
    ``specific_gravity``. ``unit_cost_per_mass`` is the optimizer's cost arm; absent is the
    uncosted path.

    Raises:
        InvalidInputError: for a non-positive total mass, an empty recipe, a fraction that is
            negative or does not close on one, a missing or non-positive gravity on a
            positive-contribution source, a closure failure, or an invalid cost.
    """
    spec = _models_gen.model(MODEL_ID)
    total = input_to_si(spec, "total_mass", total_mass)
    if not math.isfinite(total) or not total > 0.0:
        raise InvalidInputError("total_mass", "the total blend mass must be finite and positive")
    rows: list[dict[str, Any]] = input_records_to_si(spec, "sources", sources)
    if not rows:
        raise InvalidInputError("sources", "a batch of no sources has no receipt")
    unit_cost = (
        None
        if unit_cost_per_mass is None
        else scalar_si(spec, "unit_cost_per_mass", unit_cost_per_mass)
    )
    if unit_cost is not None:
        require_non_negative(unit_cost, "unit_cost_per_mass")

    fraction_sum = 0.0
    for index, row in enumerate(rows):
        fraction = float(row["mass_fraction"])
        if not math.isfinite(fraction) or fraction < 0.0:
            raise InvalidInputError(
                f"sources[{index}].mass_fraction",
                "source mass fractions must be finite and non-negative",
            )
        fraction_sum += fraction
        if not math.isfinite(fraction_sum):
            raise InvalidInputError("sources", "the source mass-fraction sum must be finite")
    if not fraction_sum > 0.0 or abs(fraction_sum - 1.0) > FRACTION_CLOSURE_TOLERANCE:
        raise InvalidInputError("sources", "source mass fractions must sum to one")

    weights = [float(row["mass_fraction"]) / fraction_sum for row in rows]
    gravities = [
        None if row["specific_gravity"] is None else float(row["specific_gravity"]) for row in rows
    ]

    receipts: list[RefineryBatchSourceReceipt] = []
    resolved_total = 0.0
    total_volume = 0.0
    for index, weight in enumerate(weights):
        mass = total * weight
        resolved_total += mass
        if weight > 0.0:
            gravity = gravities[index]
            if gravity is None:
                raise InvalidInputError(
                    f"sources[{index}].specific_gravity",
                    "a positive-contribution source needs its specific gravity",
                )
            require_positive(gravity, f"sources[{index}].specific_gravity")
            volume = mass / (gravity * WATER_DENSITY_60F_KG_M3)
            require_positive(volume, f"sources[{index}].additive_volume")
        else:
            volume = 0.0
        total_volume += volume
        receipts.append(
            RefineryBatchSourceReceipt(
                source_index=float(index),
                mass_fraction=weight,
                mass=from_si(mass, "kg"),
                specific_gravity=gravities[index],
                additive_volume=from_si(volume, "m**3"),
            )
        )

    mass_tolerance = FRACTION_CLOSURE_TOLERANCE * max(1.0, total)
    if not math.isfinite(resolved_total) or abs(resolved_total - total) > mass_tolerance:
        raise InvalidInputError(
            "total_mass",
            "the blend source masses do not close to the requested total",
        )
    require_positive(total_volume, "total_additive_volume")

    specific_gravity = total / (total_volume * WATER_DENSITY_60F_KG_M3)
    require_positive(specific_gravity, "specific_gravity")
    assay_gravity = blend_specific_gravity(weights, gravities)
    gravity_tolerance = FRACTION_CLOSURE_TOLERANCE * max(1.0, abs(assay_gravity))
    if abs(specific_gravity - assay_gravity) > gravity_tolerance:
        raise InvalidInputError(
            "specific_gravity",
            "the batch receipt specific gravity does not match the assay blend",
        )

    total_cost: float | None = None
    if unit_cost is not None:
        total_cost = total * unit_cost
        require_non_negative(total_cost, "total_cost")

    return RefineryBlendBatchResult(
        sources=tuple(receipts),
        total_additive_volume=from_si(total_volume, "m**3"),
        specific_gravity=specific_gravity,
        has_cost=unit_cost is not None,
        unit_cost_per_mass=unit_cost,
        total_cost=total_cost,
        warnings=(),
    )
