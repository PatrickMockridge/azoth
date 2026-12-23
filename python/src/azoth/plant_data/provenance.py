"""Provenance records for the plant-data application extensions.

The mass-balance reconciliation and boiler-audit methods in this package are
azoth application extensions, not NeqSim ports and not registered azoth
calculations. Their result records carry this provenance so a number cannot be
mistaken for a ported calculation result. Property values that do come from a
registered calculation name its id here; the methods themselves cite their
own sources and state their limits.

This is deliberately not a ``provenance`` block in the calculation registry's
sense: no ``specs/`` file and no ``agents/index.toml`` entry describes these
methods, and no result claims a NeqSim class as its source.
"""

from __future__ import annotations

from copy import deepcopy
from typing import Any, Final

SCHEMA_VERSION: Final = "1"

MASS_BALANCE: Final[dict[str, Any]] = {
    "schema_version": SCHEMA_VERSION,
    "kind": "application-extension",
    "extension_status": "explicit application extension accepted in the #198-#200 review",
    "port_status": "not a NeqSim port; not a registered azoth calculation",
    "method_references": [
        "Crowe (1986), reconciliation of process measurements by weighted least squares.",
        "Narasimhan and Jordache (2000), data reconciliation and gross error detection.",
        "Narasimhan and Mah (1987), generalised likelihood ratio tests for biases and losses.",
        "Adapted from ScottDuncanAI/mass-balance-skill at commit "
        "29a028839d5ce588ba3a2fe249166fa16769bf98 (MIT).",
    ],
    "registered_calculations": ["eos.water_phase"],
    "limits": [
        "Flow, density and composition reconciliation is a statistical screen, "
        "not a calibration or a proof of a loss.",
        "The pure-water density table is derived from eos.water_phase at 1 atm "
        "over 0-150 degC; other density relations are the caller's correlations.",
        "A missing or out-of-range density input is refused, not clamped or extrapolated.",
    ],
}

BOILER_AUDIT: Final[dict[str, Any]] = {
    "schema_version": SCHEMA_VERSION,
    "kind": "application-extension",
    "extension_status": "explicit application extension accepted in the #198-#200 review",
    "port_status": "not a NeqSim port; not a registered azoth calculation",
    "method_references": [
        "Steam and water states use the registered calculations eos.water_phase and "
        "eos.iapws_saturation_pressure (IAPWS-IF97).",
        "Direct efficiency, matched-load baselines and loss screens are adapted from "
        "ScottDuncanAI/Boiler-Energy-Efficiency-Audit at commit "
        "0cac2dd61e70dacca4fd2052359e265ef4816f4d (MIT).",
        "Historian measurement primitives are adapted from ScottDuncanAI/HistorianSim "
        "at commit 14e616c382a9db8026cbb4ab86bdd803d56ca72e (MIT).",
    ],
    "registered_calculations": ["eos.water_phase", "eos.iapws_saturation_pressure"],
    "limits": [
        "The audit is decision support, not a combustion test, meter calibration or "
        "guarantee of savings.",
        "Steam enthalpy assumes dry saturated steam unless superheated data are "
        "configured; saturated states are selected at the IF97 phase boundary by an "
        "application-side branch offset.",
        "Findings are statistical signatures to confirm in the field; a meter bias or "
        "bad-quality interval is excluded from savings.",
    ],
}

_EXTENSIONS: Final[dict[str, dict[str, Any]]] = {
    "mass_balance": MASS_BALANCE,
    "boiler_audit": BOILER_AUDIT,
}


def provenance(tool: str) -> dict[str, Any]:
    """Return a fresh provenance record for a plant-data application extension."""
    try:
        return deepcopy(_EXTENSIONS[tool])
    except KeyError as error:
        raise ValueError(f"unknown plant-data tool {tool!r}") from error
