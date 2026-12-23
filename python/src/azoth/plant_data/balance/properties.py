"""Density relations used to put volumetric meters on a mass basis.

A density spec in the balance model is one of:

``{"tag": "DI-201", "units": "kg/m3", "accuracy_abs": 1.0}``
    a measured density (inline densitometer, Coriolis density output).

``{"correlation": "<name>", "params": {...}, "w": <composition ref>, "T": <temperature ref>,
"accuracy_abs": 3.0}``
    a relation in concentration and temperature. Names:

    * ``water``: pure water from the registered ``eos.water_phase`` state at 1 atm
      over 0-150 degC, converted to density through that calculation's ``z_factor``.
    * ``linear_wT``: ``rho = (a + b w) (1 - c (T - Tref))``, the usual engineering fit
      for an aqueous solution; parameters ``a, b, c, Tref`` are all required.
    * ``poly_wT``: ``rho = sum c_ij w^i (T - Tref)^j``; parameters ``coef`` and ``Tref``.
    * ``table``: bilinear interpolation in a table given as ``w``, ``T`` and ``rho`` lists;
      inputs outside the table are refused rather than clamped.

``{"value": 998.0, "accuracy_abs": 2.0}``
    a fixed density.

``w`` and ``T`` refer to a tag (``{"tag": ..., "units": ...}``) or a fixed value
(``{"value": ...}``); ``w`` is a mass fraction after unit conversion.
"""

from __future__ import annotations

from functools import lru_cache

import numpy as np

__all__ = ["CORRELATIONS", "density"]

#: Domain of the pure-water table, degC. The table is derived from
#: ``eos.water_phase`` at 1 atm; its IF97 spec fixes ``R = 0.461526 kJ/(kg K)``.
WATER_T_MIN_C = 0.0
WATER_T_MAX_C = 150.0
WATER_R_SPECIFIC_J_PER_KG_K = 461.526
WATER_PRESSURE_PA = 101325.0

#: Precision used to reject a finite input outside a relation's stated domain.
_TOL = 1e-9


def _require(params: dict, names: tuple[str, ...], relation: str) -> None:
    missing = [name for name in names if name not in params]
    if missing:
        raise ValueError(f"density relation {relation!r} requires parameters: {', '.join(missing)}")


def _refuse_outside(values: np.ndarray, low: float, high: float, label: str, relation: str):
    finite = np.isfinite(values)
    outside = finite & ((values < low - _TOL) | (values > high + _TOL))
    if np.any(outside):
        raise ValueError(
            f"density relation {relation!r}: {label} outside [{low:g}, {high:g}] "
            f"at {float(values[outside][0]):g}"
        )


@lru_cache(maxsize=1)
def _water_table() -> tuple[np.ndarray, np.ndarray]:
    """Pure-water density from the registered eos.water_phase state, 0..150 degC at 1 atm."""
    from azoth.core.units import ureg
    from azoth.eos import water_phase

    times = np.arange(WATER_T_MIN_C, WATER_T_MAX_C + 0.5, 0.5)
    rho = []
    for t_c in times:
        t_k = 273.15 + float(t_c)
        state = water_phase(
            ureg.Quantity(t_k, "kelvin"),
            ureg.Quantity(WATER_PRESSURE_PA, "pascal"),
        )
        # eos.water_phase reports z = P v/(R_specific T); its spec fixes R_specific.
        z = float(state.z_factor)
        rho.append(WATER_PRESSURE_PA / (z * WATER_R_SPECIFIC_J_PER_KG_K * t_k))
    return times, np.asarray(rho)


def _water(T, _params=None):
    values = np.asarray(T, dtype=float)
    _refuse_outside(values, WATER_T_MIN_C, WATER_T_MAX_C, "temperature (degC)", "water")
    times, rho = _water_table()
    return np.interp(values, times, rho)


def _linear_wT(w, T, params):
    _require(params, ("a", "b", "c", "Tref"), "linear_wT")
    a, b, c, tref = (float(params[key]) for key in ("a", "b", "c", "Tref"))
    if c < 0 or tref == 0:
        raise ValueError("density relation 'linear_wT': c must be nonnegative and Tref nonzero")
    return (a + b * np.asarray(w, float)) * (1.0 - c * (np.asarray(T, float) - tref))


def _poly_wT(w, T, params):
    _require(params, ("coef", "Tref"), "poly_wT")
    coef = params["coef"]
    tref = float(params["Tref"])
    if not coef or any(len(row) == 0 for row in coef):
        raise ValueError("density relation 'poly_wT': coef must be a nonempty nested list")
    w = np.asarray(w, float)
    dt = np.asarray(T, float) - tref
    out = np.zeros(np.broadcast(w, dt).shape)
    for i, row in enumerate(coef):
        for j, c in enumerate(row):
            out = out + c * w**i * dt**j
    return out


def _table(w, T, params):
    _require(params, ("w", "T", "rho"), "table")
    ws = np.asarray(params["w"], float)
    ts = np.asarray(params["T"], float)
    rho = np.asarray(params["rho"], float)
    if len(ws) < 2 or len(ts) < 2 or rho.shape != (len(ws), len(ts)):
        raise ValueError(
            "density relation 'table': w and T need at least two points and rho must match"
        )
    if np.any(np.diff(ws) <= 0) or np.any(np.diff(ts) <= 0):
        raise ValueError("density relation 'table': w and T axes must be strictly increasing")
    w = np.asarray(w, float)
    T = np.asarray(T, float)
    w, T = np.broadcast_arrays(w, T)
    _refuse_outside(w, float(ws[0]), float(ws[-1]), "w", "table")
    _refuse_outside(T, float(ts[0]), float(ts[-1]), "T (degC)", "table")
    finite = np.isfinite(w) & np.isfinite(T)
    fi = np.searchsorted(ws, w) - 1
    fj = np.searchsorted(ts, T) - 1
    fi = np.clip(fi, 0, len(ws) - 2)
    fj = np.clip(fj, 0, len(ts) - 2)
    dw = np.where(len(ws) > 1, np.clip((w - ws[fi]) / (ws[fi + 1] - ws[fi]), 0, 1), 0.0)
    dt = np.where(len(ts) > 1, np.clip((T - ts[fj]) / (ts[fj + 1] - ts[fj]), 0, 1), 0.0)
    out = (
        (1 - dw) * (1 - dt) * rho[fi, fj]
        + dw * (1 - dt) * rho[fi + 1, fj]
        + (1 - dw) * dt * rho[fi, fj + 1]
        + dw * dt * rho[fi + 1, fj + 1]
    )
    return np.where(finite, out, np.nan)


CORRELATIONS = {
    "water": lambda _w, T, p: _water(T, p),
    "linear_wT": _linear_wT,
    "poly_wT": _poly_wT,
    "table": _table,
}


def density(name: str, w, T, params: dict | None = None):
    """Evaluate a named density relation (kg/m3) at mass fraction ``w`` and ``T`` degC."""
    if name not in CORRELATIONS:
        raise ValueError(f"unknown density correlation {name!r}; known: {sorted(CORRELATIONS)}")
    return CORRELATIONS[name](w, T, params or {})
