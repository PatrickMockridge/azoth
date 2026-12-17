"""``process.pipe_specification`` - nominal pipe size and schedule as an inside diameter.

As NeqSim's ``PipeBeggsAndBrills.setPipeSpecification`` computes it. Spec:
``specs/models/process/pipe_specification.toml``

The Python twin of ``crates/azoth-process/src/models/pipe_specification.rs``: the
``PIPEDATA`` table lookup by nominal size and schedule, and the wall-thickness and
inside-diameter arithmetic.
"""

from __future__ import annotations

import csv
import io
import math
from dataclasses import dataclass
from functools import cache
from typing import Any

from azoth._data import find
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import PipeSpecificationResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning

MODEL_ID = "process.pipe_specification"

#: Where the compiled table lives, as the extension reports it.
TABLE_PATH = "data/pipes/pipe_specifications.csv"

#: Metres in one inch, exact.
METERS_PER_INCH = 0.0254

#: The relative tolerance on the nominal size in inches. The input crosses the inch/metre
#: unit boundary, so an exact match would reject a listed size; sizes are 0.25 in apart.
SIZE_RELATIVE_TOLERANCE = 1.0e-9

#: The schedule column names, in the compiled table's order.
SCHEDULE_COLUMNS = (
    "ed202",
    "ld201",
    "es301",
    "bd20a",
    "bt75a",
    "dd20a",
    "fd201",
    "fd20x",
    "fd772",
    "gc20a",
    "gd20x",
    "gd22a",
    "bc21a",
)


@dataclass(frozen=True, slots=True)
class PipeSpecificationRow:
    """One nominal size row, in the units the manifest states."""

    size_in: float
    od_mm: float
    schedules: tuple[float | None, ...]


@cache
def table() -> tuple[PipeSpecificationRow, ...]:
    """The compiled table, parsed once."""
    text = find(TABLE_PATH).read_text(encoding="utf-8")
    rows: list[PipeSpecificationRow] = []
    for record in csv.DictReader(io.StringIO(text)):
        rows.append(
            PipeSpecificationRow(
                size_in=float(record["size"]),
                od_mm=float(record["od"]),
                schedules=tuple(
                    None if not record[column].strip() else float(record[column])
                    for column in SCHEDULE_COLUMNS
                ),
            )
        )
    return tuple(rows)


def schedule_index(schedule: str) -> int | None:
    """The index of a schedule column, matched ASCII case-insensitively after trimming."""
    trimmed = schedule.strip()
    lowered = trimmed.lower()
    if lowered in SCHEDULE_COLUMNS:
        return SCHEDULE_COLUMNS.index(lowered)
    return None


def dimensions(
    od_mm: float, wall_mm: float, schedule: str, nominal_in: float
) -> tuple[float, float]:
    """``(inside_diameter, wall_thickness)`` in metres, with the class's validation order."""
    wall_thickness = wall_mm / 1000.0
    outer_diameter = od_mm / 1000.0
    if (
        not math.isfinite(wall_thickness)
        or not math.isfinite(outer_diameter)
        or wall_thickness <= 0.0
        or outer_diameter <= 2.0 * wall_thickness
    ):
        raise InvalidInputError(
            "pipe_dimensions",
            f"invalid pipe dimensions for {schedule} at nominal diameter {nominal_in} inch: "
            f"wall thickness {wall_mm} mm and OD {od_mm} mm",
        )
    return outer_diameter - 2.0 * wall_thickness, wall_thickness


def _spec() -> dict[str, Any]:
    """The generated spec, imported here so the module has no import-time cycle."""
    from azoth._models_gen import model

    return model(MODEL_ID)


def pipe_specification(nominal_diameter: Q, schedule: str) -> PipeSpecificationResult:
    """The inside diameter and wall thickness for a nominal pipe size and schedule.

    Args:
        nominal_diameter: the nominal pipe size in inches.
        schedule: the schedule column name, matched ASCII case-insensitively.

    Returns:
        ``inside_diameter`` and ``wall_thickness`` in metres.

    Raises:
        InvalidInputError: for a non-positive or non-finite diameter, a blank or unknown
            schedule, a size absent from the table, a blank schedule cell, or dimensions
            that do not leave a positive inside diameter.
    """
    spec = _spec()
    warnings: list[Warning] = []
    nominal_m = float(input_to_si(spec, "nominal_diameter", nominal_diameter))
    apply_checks(checks_for(spec).on_input, {"nominal_diameter": nominal_m}.get, warnings)

    nominal_in = nominal_m / METERS_PER_INCH
    if not math.isfinite(nominal_in) or nominal_in <= 0.0:
        raise InvalidInputError(
            "nominal_diameter",
            f"Nominal pipe diameter must be finite and positive: {nominal_in}",
        )

    requested = schedule.strip()
    if not requested:
        raise InvalidInputError(
            "schedule",
            f"Pipe specification must be provided for nominal diameter {nominal_in} inch",
        )
    index = schedule_index(requested)
    if index is None:
        raise InvalidInputError(
            "schedule",
            f"Unknown pipe specification {requested} at nominal diameter {nominal_in} inch",
        )
    canonical = SCHEDULE_COLUMNS[index]

    row = next(
        (
            candidate
            for candidate in table()
            if abs(candidate.size_in - nominal_in) <= SIZE_RELATIVE_TOLERANCE * candidate.size_in
        ),
        None,
    )
    if row is None:
        raise InvalidInputError(
            "nominal_diameter",
            f"No pipe data for {requested} at nominal diameter {nominal_in} inch",
        )
    wall_mm = row.schedules[index]
    if wall_mm is None:
        raise InvalidInputError(
            "schedule",
            f"Pipe specification is not available: {canonical} at nominal diameter "
            f"{nominal_in} inch",
        )
    inside_diameter, wall_thickness = dimensions(row.od_mm, wall_mm, canonical, nominal_in)
    return PipeSpecificationResult(
        inside_diameter=from_si(inside_diameter, "m"),
        wall_thickness=from_si(wall_thickness, "m"),
        warnings=tuple(warnings),
    )
