"""Historian units: recognise a tag's quantity from its unit string and convert to base units.

Base units: mass_flow kg/h, volume_flow m3/h, density kg/m3, fraction mass
fraction, temperature degC, length m, mass kg, volume m3. Conversions use azoth's
own pint unit registry; historian spellings are normalised to the registry's names.
"""

from __future__ import annotations

import re

import numpy as np

from azoth.core.units import ureg

__all__ = ["BASE_UNITS", "normalise_units", "quantity_of", "to_base"]

BASE_UNITS = {
    "mass_flow": "kg/h",
    "volume_flow": "m3/h",
    "density": "kg/m3",
    "fraction": "mass fraction",
    "temperature": "degC",
    "length": "m",
    "mass": "kg",
    "volume": "m3",
}

_TARGETS = {
    "mass_flow": "kg/hour",
    "volume_flow": "m**3/hour",
    "density": "kg/m**3",
    "length": "m",
    "mass": "kg",
    "volume": "m**3",
}

#: Historian spellings -> pint unit expressions.
_ALIASES = {
    "kg/h": "kg/hour",
    "kg/hr": "kg/hour",
    "kgh": "kg/hour",
    "kg/s": "kg/s",
    "kg/min": "kg/min",
    "t/h": "tonne/hour",
    "te/h": "tonne/hour",
    "tonne/h": "tonne/hour",
    "tph": "tonne/hour",
    "mt/h": "tonne/hour",
    "t/d": "tonne/day",
    "tpd": "tonne/day",
    "kg/d": "kg/day",
    "lb/h": "lb/hour",
    "lb/hr": "lb/hour",
    "lbs/hr": "lb/hour",
    "pph": "lb/hour",
    "klb/h": "klb/hour",
    "klb/hr": "klb/hour",
    "lb/s": "lb/s",
    "lb/min": "lb/min",
    "g/s": "g/s",
    "g/min": "g/min",
    "m3/h": "m**3/hour",
    "m3/hr": "m**3/hour",
    "m3/s": "m**3/s",
    "m3/min": "m**3/min",
    "m3/d": "m**3/day",
    "l/h": "L/hour",
    "l/min": "L/min",
    "l/s": "L/s",
    "lpm": "L/min",
    "lps": "L/s",
    "gpm": "gallon/minute",
    "usgpm": "gallon/minute",
    "us gpm": "gallon/minute",
    "igpm": "imperial_gallon/minute",
    "bbl/d": "barrel/day",
    "bpd": "barrel/day",
    "bbl/h": "barrel/hour",
    "ft3/h": "ft**3/hour",
    "cfh": "ft**3/hour",
    "ft3/min": "ft**3/min",
    "cfm": "ft**3/min",
    "kg/m3": "kg/m**3",
    "g/l": "g/L",
    "g/cm3": "g/cm**3",
    "g/cc": "g/cm**3",
    "g/ml": "g/mL",
    "kg/l": "kg/L",
    "kg/dm3": "kg/dm**3",
    "lb/ft3": "lb/ft**3",
    "lb/gal": "lb/gallon",
    "wt%": "percent",
    "wt %": "percent",
    "w/w%": "percent",
    "%w/w": "percent",
    "mass%": "percent",
    "mass fraction": "",
    "mass frac": "",
    "kg/kg": "",
    "frac": "",
    "ppm": "ppm",
    "ppmw": "ppm",
    "mg/kg": "ppm",
    "g/kg": "g/kg",
    "ppb": "ppb",
    "brix": "percent",
    "°brix": "percent",
    "m": "m",
    "mm": "mm",
    "cm": "cm",
    "ft": "ft",
    "in": "inch",
    "kg": "kg",
    "t": "tonne",
    "te": "tonne",
    "tonne": "tonne",
    "lb": "lb",
    "m3": "m**3",
    "l": "L",
    "gal": "gallon",
    "bbl": "barrel",
    "ft3": "ft**3",
    "sg": "999.016 kg/m**3",
    "s.g.": "999.016 kg/m**3",
}

_TEMPERATURE = {"degc", "°c", "c", "deg c", "degf", "°f", "f", "deg f", "k", "kelvin"}


def normalise_units(units: str | None) -> str:
    if units is None:
        return ""
    u = str(units).strip().lower()
    u = u.replace("³", "3").replace("·", "/").replace(" per ", "/")
    return re.sub(r"\s*/\s*", "/", u)


def _pint_text(units: str) -> str | None:
    u = normalise_units(units)
    if not u:
        return None
    if u in _TEMPERATURE:
        return (
            "degC"
            if u in ("degc", "°c", "c", "deg c")
            else ("degF" if u in ("degf", "°f", "f", "deg f") else "K")
        )
    if u in ("%", "pct", "percent"):
        return "percent"
    return _ALIASES.get(u)


def quantity_of(units: str | None) -> str | None:
    """Which physical quantity a tag measures, judged from its engineering units."""
    u = normalise_units(units)
    if not u:
        return None
    if u in _TEMPERATURE:
        return "temperature"
    if u in ("%", "pct", "percent"):
        return "percent"
    text = _pint_text(units)
    if text is None:
        return None
    if text in ("percent", "ppm", "ppb", "g/kg", ""):
        return "fraction"
    try:
        q = ureg.Quantity(1.0, text)
    except (UndefinedUnitError, ValueError):
        return None
    for quantity, target in _TARGETS.items():
        try:
            q.to(target)
        except (DimensionalityError, ValueError):
            continue
        return quantity
    return None


from pint import DimensionalityError, UndefinedUnitError  # noqa: E402


def to_base(values, units: str | None, quantity: str | None = None):
    """Convert values in ``units`` to the base unit of their quantity."""
    normalise_units(units)
    q = quantity or quantity_of(units)
    arr = np.asarray(values, dtype=float)
    if q == "temperature":
        text = _pint_text(units) or "degC"
        return np.asarray(ureg.Quantity(arr, text).to("degC").magnitude, dtype=float)
    if q == "percent":
        return arr * 0.01
    if q == "fraction":
        text = _pint_text(units)
        if text == "percent":
            return arr * 0.01
        factor = {"": 1.0, "ppm": 1e-6, "ppb": 1e-9, "g/kg": 1e-3}.get(text or "")
        if factor is None:
            factor = ureg.Quantity(1.0, text).to("dimensionless").magnitude
        return arr * factor
    if q is None or q not in _TARGETS:
        raise ValueError(f"cannot convert units {units!r}")
    text = _pint_text(units)
    if text is None:
        raise ValueError(f"units {units!r} are not a known {q} unit")
    try:
        factor = ureg.Quantity(1.0, text).to(_TARGETS[q]).magnitude
    except (DimensionalityError, UndefinedUnitError, ValueError) as error:
        raise ValueError(f"units {units!r} are not a known {q} unit") from error
    return arr * factor
