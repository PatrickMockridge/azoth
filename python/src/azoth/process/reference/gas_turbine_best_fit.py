"""``process.gas_turbine_best_fit`` - the smallest catalog unit covering a demand.

As NeqSim's ``GasTurbineCatalog.findBestFit`` overloads. Spec:
``specs/models/process/gas_turbine_best_fit.toml``

The Python twin of ``crates/azoth-process/src/models/gas_turbine_best_fit.rs``.
"""

from __future__ import annotations

from typing import Any

from azoth.core.errors import InvalidInputError
from azoth.core.range import apply_checks, checks_for
from azoth.core.result import GasTurbineBestFitResult
from azoth.core.units import Q, from_si, input_to_si
from azoth.core.warnings import Warning
from azoth.process.reference.gas_turbine_catalog import (
    GasTurbineRow,
    iso_efficiency,
    table,
)

MODEL_ID = "process.gas_turbine_best_fit"


def _spec() -> dict[str, Any]:
    from azoth._models_gen import model

    return model(MODEL_ID)


def gas_turbine_best_fit(
    demand: Q,
    redundancy_factor: float,
    return_largest_if_none_fits: bool,
) -> GasTurbineBestFitResult:
    """The first catalog unit whose rated power covers ``demand * redundancy_factor``.

    Raises:
        InvalidInputError: when no entry covers the target and the fallback flag is
            false - the class's ``null`` return.
    """
    spec = _spec()
    warnings: list[Warning] = []
    demand_si = input_to_si(spec, "demand", demand)
    apply_checks(
        checks_for(spec).on_input,
        {"demand": demand_si, "redundancy_factor": redundancy_factor}.get,
        warnings,
    )

    ordered = sorted(table(), key=lambda row: row.rated_power_mw * 1.0e6)
    selected: GasTurbineRow | None
    if demand_si <= 0.0 or redundancy_factor <= 0.0:
        selected = None
    else:
        target = demand_si * redundancy_factor
        selected = next(
            (row for row in ordered if row.rated_power_mw * 1.0e6 >= target),
            None,
        )
    if selected is None and return_largest_if_none_fits:
        selected = ordered[-1] if ordered else None
    if selected is None:
        raise InvalidInputError(
            "demand",
            f"No gas turbine covers {demand_si:.6f} W at redundancy factor {redundancy_factor}",
        )

    power_w = selected.rated_power_mw * 1.0e6
    return GasTurbineBestFitResult(
        model=selected.model,
        turbine_type=selected.turbine_type,
        rated_power=from_si(power_w, "W"),
        rated_power_mw=from_si(power_w, "MW"),
        heat_rate_kj_per_kwh=selected.heat_rate_kj_per_kwh,
        iso_efficiency=iso_efficiency(selected),
        exhaust_flow=from_si(selected.exhaust_flow_kg_s, "kg/s"),
        exhaust_temperature=from_si(selected.exhaust_t_c + 273.15, "K"),
        nox_ppm_dle=selected.nox_ppm_dle,
        mass=from_si(selected.mass_tonnes * 1000.0, "t"),
        description=selected.description,
        warnings=tuple(warnings),
    )
