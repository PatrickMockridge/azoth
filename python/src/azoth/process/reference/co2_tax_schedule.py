"""``process.co2_tax_schedule`` - the Norwegian CO2 tax plus EU ETS cost by year.

As NeqSim's ``CO2TaxSchedule.getTotalNOKPerTonne(int)`` computes it. Spec:
``specs/models/process/co2_tax_schedule.toml``

The Python twin of ``crates/azoth-process/src/models/co2_tax_schedule.rs``.
"""

from __future__ import annotations

import csv
import io
import itertools
import math
from dataclasses import dataclass
from functools import cache
from typing import Any

from azoth._data import find
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import Co2TaxScheduleResult
from azoth.core.warnings import Warning

MODEL_ID = "process.co2_tax_schedule"
TABLE_PATH = "data/powergeneration/co2_tax_norway.csv"


@dataclass(frozen=True, slots=True)
class Co2TaxRow:
    """One schedule row, in NOK per tonne."""

    year: int
    total_nok_per_tonne: float


@cache
def table() -> tuple[Co2TaxRow, ...]:
    """The compiled schedule, parsed once in file order."""
    text = find(TABLE_PATH).read_text(encoding="utf-8")
    rows: list[Co2TaxRow] = []
    for record in csv.DictReader(io.StringIO(text)):
        rows.append(
            Co2TaxRow(
                year=int(record["year"]),
                total_nok_per_tonne=float(record["total_nok_per_tonne"]),
            )
        )
    return tuple(rows)


def total_for_year(rows: tuple[Co2TaxRow, ...], year: int) -> float:
    """The class's exact, interpolated and held-constant lookup, zero when empty."""
    if not rows:
        return 0.0
    if year <= rows[0].year:
        return rows[0].total_nok_per_tonne
    if year >= rows[-1].year:
        return rows[-1].total_nok_per_tonne
    for lo, hi in itertools.pairwise(rows):
        if year == lo.year:
            return lo.total_nok_per_tonne
        if lo.year < year < hi.year:
            fraction = (year - lo.year) / (hi.year - lo.year)
            return lo.total_nok_per_tonne + fraction * (
                hi.total_nok_per_tonne - lo.total_nok_per_tonne
            )
    return rows[-1].total_nok_per_tonne


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def co2_tax_schedule(year: float) -> Co2TaxScheduleResult:
    """The total CO2 cost for a calendar year, in NOK per tonne.

    Raises:
        InvalidInputError: for a non-finite, non-integral or out-of-range year.
    """
    spec = _spec()
    warnings: list[Warning] = []
    apply_checks(checks_for(spec).on_input, {"year": year}.get, warnings)

    if not math.isfinite(year) or year != math.trunc(year) or not (-(2**31) <= year <= 2**31 - 1):
        raise InvalidInputError("year", f"Calendar year must be a finite integer: {year}")
    return Co2TaxScheduleResult(
        total_nok_per_tonne=total_for_year(table(), int(year)),
        warnings=tuple(warnings),
    )
