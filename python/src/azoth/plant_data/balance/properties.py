"""Density relations used to put volumetric meters on a mass basis.

A density spec in the balance model is one of:

``{"tag": "DI-201", "units": "kg/m3", "accuracy_abs": 1.0}``
    a measured density (inline densitometer, Coriolis density output).

``{"correlation": "<name>", "params": {...}, "w": <composition ref>, "T": <temperature ref>,
"accuracy_abs": 3.0}``
    a relation in concentration and temperature. Names:

    * ``water``: pure water, Kell-type polynomial, 0-150 degC.
    * ``linear_wT``: ``rho = (a + b w) (1 - c (T - Tref))``, the usual engineering fit
      for an aqueous solution; parameters ``a, b, c, Tref``.
    * ``poly_wT``: ``rho = sum c_ij w^i (T - Tref)^j``; parameter ``coef`` is a nested list.
    * ``table``: bilinear interpolation in a table given as ``w``, ``T`` and ``rho`` lists.

``{"value": 998.0, "accuracy_abs": 2.0}``
    a fixed density.

``w`` and ``T`` refer to a tag (``{"tag": ..., "units": ...}``) or a fixed value
(``{"value": ...}``); ``w`` is a mass fraction after unit conversion.
"""

from __future__ import annotations

from functools import lru_cache

import numpy as np

__all__ = ["CORRELATIONS", "density"]


@lru_cache(maxsize=1)
def _water_table() -> tuple[np.ndarray, np.ndarray]:
    """Pure-water density from azoth's IAPWS-IF97 state over 0..150 degC at 1 atm."""
    from azoth.core.units import ureg
    from azoth.eos import water_phase

    times = np.arange(0.0, 150.5, 0.5)
    rho = []
    for t_c in times:
        state = water_phase(
            ureg.Quantity(273.15 + float(t_c), "kelvin"),
            ureg.Quantity(101325.0, "pascal"),
        )
        t_k = 273.15 + float(t_c)
        z = float(state.z_factor)
        # z = P v /(R_specific T), R_specific = 461.526 J/(kg K)
        rho.append(101325.0 / (z * 461.526 * t_k))
    return times, np.asarray(rho)


def _water(T, _params=None):
    times, values = _water_table()
    return np.interp(np.asarray(T, dtype=float), times, values)


def _linear_wT(w, T, params):
    a = params.get("a", 1000.0)
    b = params["b"]
    c = params.get("c", 0.0)
    tref = params.get("Tref", 20.0)
    return (a + b * np.asarray(w, float)) * (1.0 - c * (np.asarray(T, float) - tref))


def _poly_wT(w, T, params):
    coef = params["coef"]
    tref = params.get("Tref", 20.0)
    w = np.asarray(w, float)
    dt = np.asarray(T, float) - tref
    out = np.zeros(np.broadcast(w, dt).shape)
    for i, row in enumerate(coef):
        for j, c in enumerate(row):
            out = out + c * w**i * dt**j
    return out


def _table(w, T, params):
    ws = np.asarray(params["w"], float)
    ts = np.asarray(params["T"], float)
    rho = np.asarray(params["rho"], float).reshape(len(ws), len(ts))
    w = np.asarray(w, float)
    T = np.asarray(T, float)
    w, T = np.broadcast_arrays(w, T)
    fi = np.searchsorted(ws, w) - 1
    fj = np.searchsorted(ts, T) - 1
    fi = np.clip(fi, 0, len(ws) - 2)
    fj = np.clip(fj, 0, len(ts) - 2)
    dw = np.where(len(ws) > 1, np.clip((w - ws[fi]) / (ws[fi + 1] - ws[fi]), 0, 1), 0.0)
    dt = np.where(len(ts) > 1, np.clip((T - ts[fj]) / (ts[fj + 1] - ts[fj]), 0, 1), 0.0)
    return (
        (1 - dw) * (1 - dt) * rho[fi, fj]
        + dw * (1 - dt) * rho[fi + 1, fj]
        + (1 - dw) * dt * rho[fi, fj + 1]
        + dw * dt * rho[fi + 1, fj + 1]
    )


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
