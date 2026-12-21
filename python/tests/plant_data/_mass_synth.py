"""A small synthetic blending tank with known answers.

TK-1 mixes process water (magnetic meter, m3/h) with brine (Coriolis, kg/h, salt
analyzer) and sends product out through a pump and control valve (magnetic
meter, density meter, salt analyzer). Level is controlled. Faults are injected
with exact, known sizes so the tests can check the numbers the skill reports.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pandas as pd

from azoth._toml import dumps as toml_dumps

A_PROD, B_PROD, C_PROD = 1000.0, 700.0, 0.0003  # product density relation


def water_density(T):
    return (
        999.83952
        + 16.945176 * T
        - 7.9870401e-3 * T**2
        - 46.170461e-6 * T**3
        + 105.56302e-9 * T**4
        - 280.54253e-12 * T**5
    ) / (1.0 + 16.879850e-3 * T)


def _ar(rng, n, tau, sigma):
    a = np.exp(-1.0 / tau)
    e = rng.normal(0, sigma * np.sqrt(1 - a * a), n)
    x = np.zeros(n)
    for i in range(1, n):
        x[i] = a * x[i - 1] + e[i]
    return x


def make_plant(
    tmp: Path,
    fault: str | None = None,
    days: int = 30,
    onset_day: float = 18.0,
    size: float = 0.0,
    seed: int = 1,
) -> Path:
    rng = np.random.default_rng(seed)
    n = days * 24 * 60
    t = pd.date_range("2025-01-01", periods=n, freq="1min", tz="UTC")
    day = np.arange(n) / 1440.0
    on = day >= onset_day

    T_a = 25 + _ar(rng, n, 600, 0.5)
    T_p = 30 + _ar(rng, n, 600, 0.3)
    q_a = 5.0 + _ar(rng, n, 120, 0.05)  # m3/h water
    m_b = 3000.0 + _ar(rng, n, 120, 20)  # kg/h brine
    w_b = 0.25 + _ar(rng, n, 2000, 0.002)
    m_a = q_a * water_density(T_a)
    leak = np.where(on, size, 0.0) if fault == "leak" else np.zeros(n)
    m_p = m_a + m_b - leak  # level held: no accumulation
    w_p = m_b * w_b / (m_a + m_b)
    rho_p = (A_PROD + B_PROD * w_p) * (1 - C_PROD * (T_p - 20))
    q_p = m_p / rho_p
    x_valve = q_p / 16.0 + _ar(rng, n, 30, 0.002)  # pumped line: flow follows position
    level = 1.5 + _ar(rng, n, 60, 0.003)

    def noisy(x, rel):
        return x * (1 + _ar(rng, n, 20, rel))

    vals = {
        "FIC-101.PV": noisy(q_a, 0.003),
        "TI-101": T_a + rng.normal(0, 0.05, n),
        "FI-102": noisy(m_b, 0.001),
        "AI-102": w_b * 100 + rng.normal(0, 0.05, n),
        "FI-103": noisy(q_p, 0.003),
        "DI-103": rho_p + rng.normal(0, 0.3, n),
        "TI-103": T_p + rng.normal(0, 0.05, n),
        "AI-103": w_p * 100 + rng.normal(0, 0.05, n),
        "LIC-101.PV": level,
        "FV-103.POS": x_valve * 100,
    }
    if fault == "product_meter_low":
        vals["FI-103"] = vals["FI-103"] - np.where(on, size, 0.0)
    if fault == "product_analyzer_high":
        vals["AI-103"] = vals["AI-103"] + np.where(on, size, 0.0)

    long = pd.concat(
        [
            pd.DataFrame({"tag": k, "timestamp": t, "value": v, "quality": 0})
            for k, v in vals.items()
        ]
    )
    tmp.mkdir(parents=True, exist_ok=True)
    long.to_csv(tmp / "history.csv", index=False)
    pd.DataFrame(
        [
            ("FIC-101.PV", "Process water flow (magnetic)", "m3/h"),
            ("TI-101", "Process water temperature", "degC"),
            ("FI-102", "Brine mass flow (Coriolis)", "kg/h"),
            ("AI-102", "Brine NaCl analyzer", "wt%"),
            ("FI-103", "Product flow (magnetic)", "m3/h"),
            ("DI-103", "Product density", "kg/m3"),
            ("TI-103", "Product temperature", "degC"),
            ("AI-103", "Product NaCl analyzer", "wt%"),
            ("LIC-101.PV", "Tank level", "m"),
            ("FV-103.POS", "Product valve position", "%"),
        ],
        columns=["tag", "description", "units"],
    ).to_csv(tmp / "tags.csv", index=False)
    topo = {
        "plant": "TK-1 blender",
        "equipment": [{"id": "TK-1", "kind": "tank"}, {"id": "P-1", "kind": "centrifugal_pump"}],
        "boundaries": [
            {"id": "WATER", "name": "process water", "direction": "source"},
            {"id": "BRINE", "name": "brine from storage", "direction": "source"},
            {"id": "PROD", "name": "product to storage", "direction": "sink"},
        ],
        "streams": [
            {
                "id": "SA",
                "from": "WATER",
                "to": "TK-1",
                "service": "process water",
                "instruments": ["FT-101", "TI-101"],
                "readouts": {"FT-101": ["FIC-101"]},
            },
            {
                "id": "SB",
                "from": "BRINE",
                "to": "TK-1",
                "service": "brine",
                "instruments": ["FI-102", "AI-102"],
            },
            {"id": "SP1", "from": "TK-1", "to": "P-1", "service": "product"},
            {
                "id": "SP2",
                "from": "P-1",
                "to": "PROD",
                "service": "product",
                "instruments": ["FI-103", "DI-103", "TI-103", "AI-103"],
                "valves": ["FV-103"],
            },
        ],
        "levels": {"TK-1": ["LT-101", "LIC-101"]},
    }
    (tmp / "topology.toml").write_text(toml_dumps(topo), encoding="utf-8", newline="\n")
    return tmp


def complete_model(model: dict) -> dict:
    """What Claude would fill in from the (synthetic) process description."""
    rel = {
        "correlation": "linear_wT",
        "params": {"a": A_PROD, "b": B_PROD, "c": C_PROD, "Tref": 20.0},
    }
    for s in model["streams"]:
        if s["name"].startswith("process water"):
            s["density"] = {
                "correlation": "water",
                "T": {"tag": "TI-101", "units": "degC"},
                "accuracy_abs": 0.5,
            }
            s["composition"] = {"NaCl": {"value": 0.0}}
        if s["name"].startswith("brine"):
            s["composition"]["NaCl"]["accuracy_abs"] = 0.2
            s["density_reading"] = {"value": 1190.0, "source": "brine data sheet, 25 wt% NaCl"}
        if s["name"].startswith("TK-1"):
            s["composition"]["NaCl"]["accuracy_abs"] = 0.2
            s["density_check"] = dict(
                rel,
                w={"tag": "AI-103", "units": "wt%"},
                T={"tag": "TI-103", "units": "degC"},
                accuracy_abs=3.0,
            )
    model["components"] = ["NaCl"]
    for s in model["streams"]:
        comp = s.get("composition") or {}
        if "NaOH" in comp or any(k.startswith("TODO") for k in comp):
            pass
    inv = model["inventories"][0]
    inv["level"]["accuracy_abs"] = 0.005
    inv["geometry"] = {"type": "vertical_cylinder", "diameter_m": 2.0, "fixed_volume_m3": 0.5}
    inv["density"] = dict(
        rel,
        w={"tag": "AI-103", "units": "wt%"},
        T={"tag": "TI-103", "units": "degC"},
        accuracy_abs=3.0,
    )
    inv["composition"] = {
        "same_as_stream": next(s["id"] for s in model["streams"] if s["name"].startswith("TK-1"))
    }
    model["baseline"] = {"start": "2025-01-01 00:00+00:00", "end": "2025-01-11 00:00+00:00"}
    return model
