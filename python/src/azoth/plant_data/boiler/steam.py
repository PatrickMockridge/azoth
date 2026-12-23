"""Steam and water enthalpies from azoth's registered IAPWS-IF97 calculations.

The audit's inputs are in imperial units (psia, degF, Btu/lb); azoth's
``eos.water_phase`` and ``eos.iapws_saturation_pressure`` take SI. Conversion
happens through azoth's unit registry at this boundary. The audit method is an
application extension (see ``azoth.plant_data.provenance``), not a NeqSim port.
"""

from __future__ import annotations

import math
from functools import lru_cache

import numpy as np

from azoth.core.units import ureg
from azoth.eos import iapws_saturation_pressure, water_phase

#: From the ``eos.water_phase`` spec: IF97 uses the molar mass 0.01801528 kg/mol.
WATER_MOLAR_MASS_KG_PER_MOL = 0.01801528
#: The IF97 phase selector needs a state just inside the superheated/liquid branch.
SATURATION_BRANCH_OFFSET_K = 1e-4


def _fahrenheit_to_kelvin(temp_f: float) -> float:
    return float(ureg.Quantity(float(temp_f), "degF").to("kelvin").magnitude)


def _psia_to_pascal(psia: float) -> float:
    return float(ureg.Quantity(float(psia), "psi").to("pascal").magnitude)


@lru_cache(maxsize=1)
def _sat_endpoints() -> tuple[float, float]:
    low = float(
        iapws_saturation_pressure(ureg.Quantity(273.16, "kelvin")).p_sat.to("pascal").magnitude
    )
    high = float(
        iapws_saturation_pressure(ureg.Quantity(647.09, "kelvin")).p_sat.to("pascal").magnitude
    )
    return low, high


@lru_cache(maxsize=1)
def _sat_curve() -> tuple[np.ndarray, np.ndarray]:
    """A coarse exact grid of registered saturation pressures, used only to bracket a root."""
    temperatures = np.linspace(273.16, 647.09, 161)
    pressures = np.array(
        [
            float(
                iapws_saturation_pressure(ureg.Quantity(t, "kelvin")).p_sat.to("pascal").magnitude
            )
            for t in temperatures
        ]
    )
    return temperatures, pressures


@lru_cache(maxsize=4096)
def _sat_temperature(p_pa: float) -> float:
    """Invert registered ``eos.iapws_saturation_pressure`` for saturation temperature (K).

    This is an application-side root find around the registered forward IF97
    calculation, not a second saturation correlation. The coarse curve only
    supplies a bracket; the returned value satisfies the registered pressure
    curve to a 1e-4 K temperature tolerance.
    """
    p_low, p_high = _sat_endpoints()
    if not (p_low <= p_pa <= p_high):
        raise ValueError(f"saturation pressure {p_pa:g} Pa is outside the IF97 Region 4 curve")
    temperatures, pressures = _sat_curve()
    index = int(np.searchsorted(pressures, p_pa)) - 1
    lo = float(temperatures[max(0, index)])
    hi = float(temperatures[min(len(temperatures) - 1, index + 1)])
    for _ in range(16):
        if hi - lo <= 1e-4:
            break
        mid = 0.5 * (lo + hi)
        p_sat = iapws_saturation_pressure(ureg.Quantity(mid, "kelvin")).p_sat.to("pascal").magnitude
        if p_sat < p_pa:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


@lru_cache(maxsize=4096)
def _enthalpy_btu_lb(t_k: float, p_pa: float) -> float:
    result = water_phase(ureg.Quantity(t_k, "kelvin"), ureg.Quantity(p_pa, "pascal"))
    if result.CALC_ID != "eos.water_phase":
        raise RuntimeError(f"unexpected property result {result.CALC_ID!r}")
    j_per_mol = float(result.h.to("joule/mole").magnitude)
    j_per_kg = j_per_mol / WATER_MOLAR_MASS_KG_PER_MOL
    return float(ureg.Quantity(j_per_kg, "J/kg").to("Btu/lb").magnitude)


@lru_cache(maxsize=512)
def steam_anchor_btu_lb(psia: float, superheat_f: float | None) -> float:
    """Dry saturated steam (or superheated at ``superheat_f``) enthalpy, Btu/lb."""
    p_pa = _psia_to_pascal(psia)
    try:
        tsat = _sat_temperature(p_pa)
        if superheat_f is None:
            t_k = min(tsat + SATURATION_BRANCH_OFFSET_K, 647.09)
            return _enthalpy_btu_lb(t_k, p_pa)
        t_k = _fahrenheit_to_kelvin(superheat_f)
        if t_k <= tsat:
            return math.nan
        return _enthalpy_btu_lb(t_k, p_pa)
    except (ValueError, RuntimeError):
        return math.nan


@lru_cache(maxsize=4096)
def liquid_anchor_btu_lb(psia: float, temp_f: float) -> float:
    """Compressed-liquid enthalpy at ``temp_f``; NaN when that state is not liquid."""
    p_pa = _psia_to_pascal(psia)
    t_k = _fahrenheit_to_kelvin(temp_f)
    if not (273.15 <= t_k < 647.096):
        return math.nan
    try:
        p_sat = float(
            iapws_saturation_pressure(ureg.Quantity(t_k, "kelvin")).p_sat.to("pascal").magnitude
        )
    except (ValueError, RuntimeError):
        return math.nan
    if p_pa < p_sat:
        return math.nan
    try:
        return _enthalpy_btu_lb(t_k, p_pa)
    except (ValueError, RuntimeError):
        return math.nan


@lru_cache(maxsize=512)
def saturated_liquid_btu_lb(psia: float) -> float:
    p_pa = _psia_to_pascal(psia)
    tsat = _sat_temperature(p_pa)
    return _enthalpy_btu_lb(max(tsat - SATURATION_BRANCH_OFFSET_K, 273.16), p_pa)
