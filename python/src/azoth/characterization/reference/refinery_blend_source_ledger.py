"""``characterization.refinery_blend_source_ledger`` - a batch's receipts under caller labels.

Spec: ``specs/models/characterization/refinery_blend_source_ledger.toml``. Oracle:
``validation/neqsim/captures/refinery_blend_probe.tsv``.

Mirrors ``crates/azoth-characterization/src/refinery_blend_source_ledger.rs`` line for line.
"""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any

from azoth import _models_gen
from azoth.characterization.reference._refinery import FRACTION_CLOSURE_TOLERANCE
from azoth.core.errors import InvalidInputError
from azoth.core.result import RefineryBlendSourceLedgerResult, RefineryLedgerReceipt
from azoth.core.units import from_si, input_records_to_si, input_to_si

MODEL_ID = "characterization.refinery_blend_source_ledger"


def refinery_blend_source_ledger(
    batch_total_mass: Any,
    batch_total_additive_volume: Any,
    sources: Sequence[Mapping[str, Any]],
) -> RefineryBlendSourceLedgerResult:
    """A batch's source receipts under caller labels.

    ``sources`` is one mapping per source, keyed by ``identifier``, ``mass_fraction``, ``mass``,
    ``specific_gravity`` and ``additive_volume``.

    Raises:
        InvalidInputError: for an empty ledger, an empty or padded identifier, a repeated
            identifier, or receipts whose mass or volume does not close to the batch totals.
    """
    spec = _models_gen.model(MODEL_ID)
    total_mass = input_to_si(spec, "batch_total_mass", batch_total_mass)
    total_volume = input_to_si(spec, "batch_total_additive_volume", batch_total_additive_volume)
    rows: list[dict[str, Any]] = input_records_to_si(spec, "sources", sources)
    if not rows:
        raise InvalidInputError("sources", "a ledger of no sources has no receipts")

    receipts: list[RefineryLedgerReceipt] = []
    resolved_mass = 0.0
    resolved_volume = 0.0
    identifiers: list[str] = []
    for index, row in enumerate(rows):
        identifier = str(row["identifier"])
        if not identifier or identifier.strip() != identifier:
            raise InvalidInputError(
                f"sources[{index}].identifier",
                "source identifiers must be nonblank and have no surrounding whitespace",
            )
        if identifier in identifiers:
            raise InvalidInputError(
                f"sources[{index}].identifier", "source identifiers must be unique"
            )
        identifiers.append(identifier)
        mass_fraction = float(row["mass_fraction"])
        mass = float(row["mass"])
        specific_gravity = float(row["specific_gravity"])
        additive_volume = float(row["additive_volume"])
        resolved_mass += mass
        resolved_volume += additive_volume
        receipts.append(
            RefineryLedgerReceipt(
                source_index=float(index),
                identifier=identifier,
                mass_fraction=mass_fraction,
                mass=from_si(mass, "kg"),
                specific_gravity=specific_gravity,
                additive_volume=from_si(additive_volume, "m**3"),
                contributing=mass_fraction > 0.0,
            )
        )

    mass_tolerance = FRACTION_CLOSURE_TOLERANCE * max(1.0, abs(total_mass))
    if not math.isfinite(resolved_mass) or abs(resolved_mass - total_mass) > mass_tolerance:
        raise InvalidInputError(
            "batch_total_mass", "the source-ledger mass does not close to the batch"
        )
    volume_tolerance = FRACTION_CLOSURE_TOLERANCE * max(1.0, abs(total_volume))
    if not math.isfinite(resolved_volume) or abs(resolved_volume - total_volume) > volume_tolerance:
        raise InvalidInputError(
            "batch_total_additive_volume",
            "the source-ledger additive volume does not close to the batch",
        )

    return RefineryBlendSourceLedgerResult(receipts=tuple(receipts), warnings=())
