"""Steam and water enthalpies from azoth's IAPWS-IF97 state.

The audit's inputs are in imperial units (psia, degF, Btu/lb); azoth's
``eos.water_phase`` takes SI. Conversion happens at this boundary only.
"""

from __future__ import annotations

import math
from functools import lru_cache

from azoth.core.units import ureg
from azoth.eos import iapws_saturation_pressure

BTU_PER_LB_PER_KJ_KG = 0.429922614
PSI_TO_PA = 6894.757293168
MOLAR_MASS = 0.01801528  # kg/mol


def _sat_temperature(p_pa: float) -> float:
    """Saturation temperature (K) at pressure p_pa, by bisection on IF97 Region 4."""
    lo, hi = 273.16, 647.09
    for _ in range(70):
        mid = 0.5 * (lo + hi)
        p_sat = iapws_saturation_pressure(ureg.Quantity(mid, "kelvin")).p_sat.to("pascal").magnitude
        if p_sat < p_pa:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


@lru_cache(maxsize=4096)
def _enthalpy_btu_lb(t_k: float, p_pa: float) -> float:
    from azoth.eos import water_phase as state

    result = state(ureg.Quantity(t_k, "kelvin"), ureg.Quantity(p_pa, "pascal"))
    j_per_mol = result.h.to("joule/mole").magnitude
    return j_per_mol / MOLAR_MASS * BTU_PER_LB_PER_KJ_KG / 1000.0


@lru_cache(maxsize=512)
def steam_anchor_btu_lb(psia: float, superheat_f: float | None) -> float:
    """Dry saturated steam (or superheated at ``superheat_f``) enthalpy, Btu/lb."""
    p_pa = psia * PSI_TO_PA
    try:
        tsat = _sat_temperature(p_pa)
    except Exception:
        return math.nan
    if superheat_f is None:
        t_k = min(tsat + 1e-4, 647.0)
        return _enthalpy_btu_lb(t_k, p_pa)
    t_k = (superheat_f - 32.0) * 5.0 / 9.0 + 273.15
    if t_k <= tsat:
        return math.nan
    return _enthalpy_btu_lb(t_k, p_pa)


@lru_cache(maxsize=4096)
def liquid_anchor_btu_lb(psia: float, temp_f: float) -> float:
    """Compressed-liquid enthalpy at ``temp_f``; NaN when that state is not liquid."""
    p_pa = psia * PSI_TO_PA
    t_k = (temp_f - 32.0) * 5.0 / 9.0 + 273.15
    try:
        tsat = _sat_temperature(p_pa)
    except Exception:
        return math.nan
    if t_k >= tsat:
        return math.nan
    return _enthalpy_btu_lb(t_k, p_pa)


@lru_cache(maxsize=512)
def saturated_liquid_btu_lb(psia: float) -> float:
    p_pa = psia * PSI_TO_PA
    tsat = _sat_temperature(p_pa)
    return _enthalpy_btu_lb(max(tsat - 1e-4, 273.16), p_pa)
