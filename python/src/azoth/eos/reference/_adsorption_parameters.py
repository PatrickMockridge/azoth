"""The adsorption parameter table behind the four isotherm calculations.

NeqSim's ``LangmuirAdsorption``, ``FreundlichAdsorption``, ``SipsAdsorption`` and
``BETAdsorption`` read ``SELECT * FROM adsorptionparameters WHERE name = ? AND Solid = ?``;
this is that table, compiled to ``data/adsorption/adsorption_parameters.csv`` from the
vendored CSV. **Every row is complete**, which is the measurement that makes the classes'
DRA fallback (a missing isotherm-specific column) unreachable here: the builder refuses an
empty cell before the table is written.
"""

from __future__ import annotations

import csv
import io
import math
from dataclasses import dataclass
from functools import cache

from azoth._data import find

TABLE_PATH = "data/adsorption/adsorption_parameters.csv"

#: ``ThermodynamicConstantsInterface.R``, the gas constant the van't Hoff correction reads.
GAS_CONSTANT = 8.3144621


@dataclass(frozen=True, slots=True)
class AdsorptionParameters:
    """One row of the table, in the units the manifest states."""

    name: str
    solid: str
    eps: float
    z0: float
    beta: float
    qmax: float
    k_langmuir: float
    c_bet: float
    tempref: float
    dh_ads: float
    k_freundlich: float
    n_freundlich: float
    k_sips: float
    n_sips: float


@cache
def table() -> dict[tuple[str, str], AdsorptionParameters]:
    """The compiled table by ``(component, solid)``; the first row wins, as the class's
    ``dataSet.next()`` takes the first."""
    text = find(TABLE_PATH).read_text(encoding="utf-8")
    rows: dict[tuple[str, str], AdsorptionParameters] = {}
    for row in csv.DictReader(io.StringIO(text)):
        key = (row["name"], row["solid"])
        rows.setdefault(
            key,
            AdsorptionParameters(
                name=row["name"],
                solid=row["solid"],
                eps=float(row["eps"]),
                z0=float(row["z0"]),
                beta=float(row["beta"]),
                qmax=float(row["qmax"]),
                k_langmuir=float(row["k_langmuir"]),
                c_bet=float(row["c_bet"]),
                tempref=float(row["tempref"]),
                dh_ads=float(row["dh_ads"]),
                k_freundlich=float(row["k_freundlich"]),
                n_freundlich=float(row["n_freundlich"]),
                k_sips=float(row["k_sips"]),
                n_sips=float(row["n_sips"]),
            ),
        )
    return rows


def lookup(component: str, solid: str) -> AdsorptionParameters | None:
    """A pair by exact equality, or ``None``."""
    return table().get((component, solid))


def corrected(k: float, dh_ads: float, temperature: float, tempref: float) -> float:
    """The classes' temperature correction, ``k * exp(-dH/R * (1/T - 1/Tref))``."""
    return k * math.exp(-dh_ads / GAS_CONSTANT * (1.0 / temperature - 1.0 / tempref))


__all__ = [
    "GAS_CONSTANT",
    "TABLE_PATH",
    "AdsorptionParameters",
    "corrected",
    "lookup",
    "table",
]
