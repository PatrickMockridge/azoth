"""``process.gas_turbine_catalog`` - one gas-turbine catalog entry by model name.

As NeqSim's ``GasTurbineCatalog.get(String)`` and the ``GasTurbineSpec`` getters
compute it. Spec: ``specs/models/process/gas_turbine_catalog.toml``

The Python twin of ``crates/azoth-process/src/models/gas_turbine_catalog.rs``.
"""

from __future__ import annotations

import csv
import io
from dataclasses import dataclass
from functools import cache
from typing import Any

from azoth._data import find
from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GasTurbineCatalogResult
from azoth.core.units import from_si
from azoth.core.warnings import Warning

MODEL_ID = "process.gas_turbine_catalog"
TABLE_PATH = "data/powergeneration/gas_turbine_catalog.csv"


@dataclass(frozen=True, slots=True)
class GasTurbineRow:
    """One catalog row, in the source's units."""

    model: str
    turbine_type: str
    rated_power_mw: float
    heat_rate_kj_per_kwh: float
    exhaust_flow_kg_s: float
    exhaust_t_c: float
    nox_ppm_dle: float
    mass_tonnes: float
    description: str


@cache
def table() -> tuple[GasTurbineRow, ...]:
    """The compiled catalog, parsed once in file order."""
    text = find(TABLE_PATH).read_text(encoding="utf-8")
    rows: list[GasTurbineRow] = []
    for record in csv.DictReader(io.StringIO(text)):
        rows.append(
            GasTurbineRow(
                model=record["model"].strip(),
                turbine_type=record["type"].strip(),
                rated_power_mw=float(record["rated_power_mw"]),
                heat_rate_kj_per_kwh=float(record["heat_rate_kj_per_kwh"]),
                exhaust_flow_kg_s=float(record["exhaust_flow_kg_s"]),
                exhaust_t_c=float(record["exhaust_t_c"]),
                nox_ppm_dle=float(record["nox_ppm_dle"]),
                mass_tonnes=float(record["mass_tonnes"]),
                description=record["description"].strip(),
            )
        )
    return tuple(rows)


def normalize_model(model: str) -> str:
    """Trim, lowercase, and replace spaces and hyphens with underscores."""
    return model.strip().lower().replace(" ", "_").replace("-", "_")


def find_model(model: str) -> GasTurbineRow | None:
    """The row whose normalised model matches, in catalog order."""
    key = normalize_model(model)
    return next((row for row in table() if normalize_model(row.model) == key), None)


def iso_efficiency(row: GasTurbineRow) -> float:
    """The class's ``3600 / heatRate`` with zero for a non-positive rate."""
    if row.heat_rate_kj_per_kwh <= 0.0:
        return 0.0
    return 3600.0 / row.heat_rate_kj_per_kwh


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def gas_turbine_catalog(model: str) -> GasTurbineCatalogResult:
    """The catalog entry selected by model name.

    Raises:
        InvalidInputError: for a blank or unknown model name.
    """
    spec = _spec()
    warnings: list[Warning] = []
    apply_checks(checks_for(spec).on_input, lambda _quantity: None, warnings)

    row = find_model(model)
    if row is None:
        raise InvalidInputError("model", f"Unknown gas turbine model: {model.strip()}")

    power_w = row.rated_power_mw * 1.0e6
    return GasTurbineCatalogResult(
        model=row.model,
        turbine_type=row.turbine_type,
        rated_power=from_si(power_w, "W"),
        rated_power_mw=from_si(power_w, "MW"),
        heat_rate_kj_per_kwh=row.heat_rate_kj_per_kwh,
        iso_efficiency=iso_efficiency(row),
        exhaust_flow=from_si(row.exhaust_flow_kg_s, "kg/s"),
        exhaust_temperature=from_si(row.exhaust_t_c + 273.15, "K"),
        nox_ppm_dle=row.nox_ppm_dle,
        mass=from_si(row.mass_tonnes * 1000.0, "t"),
        description=row.description,
        warnings=tuple(warnings),
    )
