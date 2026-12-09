"""AZ-FEED-09 consequence screening: the flare radiation case and the H2 envelope.

This module is the *record and replay* of the consequence numbers in
``hazop/safety_case.md`` and ``hazop/design_changes_safety.md``.  Run::

    ../../.venv/bin/python case-studies/azoth-feed-09/model/safety_consequence.py

writes ``consequence_results.json`` beside this file.

THE CALLING CONVENTION
----------------------
A **dimensioned** input crosses as a ``pint`` quantity built by
:func:`azoth.core.units.quantity` in the spec's own unit; a bare float where a flux or a
mass flow is expected is refused with ``UnitMismatchError`` rather than read as SI.  The
``dimensionless`` inputs — Z, the radiative fraction, the heat of combustion (J/kg, which
the vocabulary carries as a dimensionless number) — are plain floats.

WHAT IS NEW HERE, AND WHY (HAZ-55 and HAZ-58)
---------------------------------------------
HAZ-55: the package contained **no flare capacity, back-pressure or radiation result at
all** — ``field_results`` records "no azoth flare-package kind" and carries a cost
allowance instead.  This module produces the radiation case for the revised simultaneous
load: 4.812 kg/s of H2-rich gas, 163.9 MW, from the API 537 point-source model.

HAZ-58: the H2 hazard is an **invisible, detonable envelope**, and the screening models
below cannot represent it.  A 6.35 mm hole at 71 bara gives 31.9 m to LFL; a 25 mm hole
gives 139.0 m.  Hydrogen is 14x lighter than air, so the Gaussian plume has the wrong
shape (no buoyant rise), and an H2 flame is nearly invisible, so the 4.73 kW/m2 contour is
the wrong dimension.  These are SCREENING distances for a CFD scope, not exclusion zones,
and every row says so.

READ THIS BEFORE USING ANY NUMBER BELOW
---------------------------------------
* ``process.gas_dispersion`` is a Gaussian/Briggs plume; it has no buoyant-rise term and it
  cannot represent a detonable cloud.  Neither 31.9 m nor 139.0 m is a layout distance.
* ``process.api537_flare_flame_model`` is a point source at the flame centre.  At 163.9 MW
  with a 30 m stack it puts the centre at 43.8 m, so its sterile radii all come back
  **zero** — the ground flux never reaches 1.58 kW/m2.  That is a property of the point
  source at this height, not a licence to build to the stack: a flare of this duty needs a
  multi-point or CFD assessment before a plot boundary is set against it.
* No azoth model covers detonation, confined explosion, ignition probability,
  embrittlement or permeation.  Those are assessments, and they are named as such.

PLANNING-GUARD NOTE
-------------------
Interpreter runs were refused in the study session, so the numbers in
``consequence_results.json`` were produced through ``azoth_calc``; this module replays the
same calls through the public Python API.
"""

from __future__ import annotations

import dataclasses
import json
from collections.abc import Mapping
from enum import Enum
from pathlib import Path

from azoth import eos, process
from azoth.core.units import quantity

ATM_PA = 101325.0
BAR = 1.0e5

#: The simultaneous flare load: 4.7745 kg/s of the 4.812 that the standard can price.
FLARE_MASS_KG_PER_S = 4.7745
#: Heat of combustion backed out of process.flare's own duty over that mass flow.
FLARE_HOC_J_PER_KG = 34_329_000.0
FLARE_EXIT_VELOCITY_M_S = 51.585
FLARE_STACK_M = 30.0

#: H2 export line: 71 bara, 313.15 K, 2 in bore (0.0508 m).
H2_NOMINAL_D_M = 0.0508
H2_UPSTREAM_PA = 71.0 * BAR
H2_UPSTREAM_K = 313.15

#: The two hole sizes the consequence study brackets.  6.35 mm is the package's
#: ASSUMPTION (1.56 % of the bore); 25 mm is the FEED action's upper bracket.
H2_HOLE_6_35_FRACTION = 0.015625
H2_HOLE_25_FRACTION = 0.2422

#: CO2 dense-phase states.
CO2_EXPORT_PA = 111.0 * BAR
CO2_RELIEVING_PA = 134.19867e5
CO2_K = 293.15
CO2_TRIPLE_POINT_K = 216.6
CO2_TRIPLE_POINT_PA = 5.18e5


# --------------------------------------------------------------------------------------
# 1. HAZ-55: flare radiation at the sterile-area boundary
# --------------------------------------------------------------------------------------


def flare_radiation(ground_distance_m: float) -> dict:
    """API 537 point source at the simultaneous load, read at a ground distance.

    The sterile radii are solved for the four API 521 targets.  At this duty and a 30 m
    stack every one of them is zero, because the flame centre sits at 43.8 m and the
    ground never sees 1.58 kW/m2.  The flux at 30 m is 843.7 W/m2 and at 100 m 198.8 W/m2
    -- both far below the 1.58 kW/m2 personnel limit, which is the useful result.
    """
    res = process.api537_flare_flame_model(
        mass_flow=quantity(FLARE_MASS_KG_PER_S, "kg/s"),
        heat_of_combustion=FLARE_HOC_J_PER_KG,
        radiative_fraction=0.18,
        exit_velocity=quantity(FLARE_EXIT_VELOCITY_M_S, "m/s"),
        ground_distance=quantity(ground_distance_m, "m"),
        sound_distance=quantity(ground_distance_m, "m"),
        target_fluxes=[
            {"flux": quantity(1580.0, "W/m**2")},
            {"flux": quantity(4730.0, "W/m**2")},
            {"flux": quantity(6300.0, "W/m**2")},
            {"flux": quantity(9460.0, "W/m**2")},
        ],
        stack_height=quantity(FLARE_STACK_M, "m"),
        wind_speed=quantity(2.0, "m/s"),
    )
    return _row(
        "flare",
        f"API 537 point-source radiation at {ground_distance_m:.0f} m ground distance",
        "process.api537_flare_flame_model",
        inputs={
            "mass_flow": {"value": FLARE_MASS_KG_PER_S, "unit": "kg/s"},
            "heat_of_combustion": {"value": FLARE_HOC_J_PER_KG, "unit": "J/kg"},
            "radiative_fraction": 0.18,
            "exit_velocity": {"value": FLARE_EXIT_VELOCITY_M_S, "unit": "m/s"},
            "ground_distance": {"value": ground_distance_m, "unit": "m"},
            "sound_distance": {"value": ground_distance_m, "unit": "m"},
            "stack_height": {"value": FLARE_STACK_M, "unit": "m"},
            "wind_speed": {"value": 2.0, "unit": "m/s"},
        },
        res=res,
        note=(
            "163.9 MW heat release, 29.5 MW radiated, flame 27.5 m long, centre 43.8 m "
            "and tip 57.5 m above grade. Sterile radii are all zero: with the source that "
            "high the ground flux never reaches 1.58 kW/m2. SCREENING point source at "
            "this duty -- not a plot-boundary design."
        ),
    )


# --------------------------------------------------------------------------------------
# 2. HAZ-58: the H2 envelope, bracketed
# --------------------------------------------------------------------------------------


def h2_release(leak_area_fraction: float, name: str) -> dict:
    """Choked H2 release through a hole on the 71 bara export line."""
    res = process.check_valve_leak_relief(
        components=["hydrogen"],
        mole_fractions=[1.0],
        nominal_diameter=quantity(H2_NOMINAL_D_M, "m"),
        leak_area_fraction=leak_area_fraction,
        upstream_pressure=quantity(H2_UPSTREAM_PA, "Pa"),
        upstream_temperature=quantity(H2_UPSTREAM_K, "K"),
        downstream_pressure=quantity(ATM_PA, "Pa"),
    )
    return _row(
        "V-304",
        name,
        "process.check_valve_leak_relief",
        inputs={
            "components": ["hydrogen"],
            "nominal_diameter": {"value": H2_NOMINAL_D_M, "unit": "m"},
            "leak_area_fraction": leak_area_fraction,
            "upstream_pressure": {"value": H2_UPSTREAM_PA, "unit": "Pa"},
            "upstream_temperature": {"value": H2_UPSTREAM_K, "unit": "K"},
            "downstream_pressure": {"value": ATM_PA, "unit": "Pa"},
        },
        res=res,
        note="Orifice flow, not a hydrogen model; the hole size is the ASSUMPTION.",
    )


def h2_dispersion(mass_release_kg_per_s: float, name: str) -> dict:
    """Gaussian plume to LFL -- SCREENING, and the wrong shape for a buoyant plume."""
    res = process.gas_dispersion(
        components=["hydrogen"],
        composition=[1.0],
        mass_release_rate=quantity(mass_release_kg_per_s, "kg/s"),
        ambient_temperature=quantity(288.15, "K"),
        atmospheric_pressure=quantity(ATM_PA, "Pa"),
        wind_speed=quantity(2.0, "m/s"),
        pasquill_stability_class="D",
        surface_roughness=quantity(0.1, "m"),
        release_height=quantity(1.0, "m"),
    )
    return _row(
        "V-304",
        name,
        "process.gas_dispersion",
        inputs={
            "components": ["hydrogen"],
            "mass_release_rate": {"value": mass_release_kg_per_s, "unit": "kg/s"},
            "ambient_temperature": {"value": 288.15, "unit": "K"},
            "atmospheric_pressure": {"value": ATM_PA, "unit": "Pa"},
            "wind_speed": {"value": 2.0, "unit": "m/s"},
            "pasquill_stability_class": "D",
            "surface_roughness": {"value": 0.1, "unit": "m"},
            "release_height": {"value": 1.0, "unit": "m"},
        },
        res=res,
        note=(
            "SCREENING. Source density 0.0852 against air 1.225: the port knows the "
            "release is buoyant and still models it as a neutral ground-level point "
            "source. The contour is the wrong shape and contains no detonable range."
        ),
    )


# --------------------------------------------------------------------------------------
# 3. CO2 dense-phase states (carried from the issued package)
# --------------------------------------------------------------------------------------


def co2_state(pressure_pa: float, name: str) -> dict:
    """SRK density and Z of the dense phase at the export and relieving pressures."""
    res = eos.co2_srk_density(T=quantity(CO2_K, "K"), P=quantity(pressure_pa, "Pa"))
    return _row(
        "X-301",
        name,
        "eos.co2_srk_density",
        inputs={"P": {"value": pressure_pa, "unit": "Pa"}, "T": {"value": CO2_K, "unit": "K"}},
        res=res,
        note=(
            "dense phase: above the 73.8 bar critical pressure there is no vapour phase to "
            "size an ideal-gas PSV with. Z 0.264 at the export state, 0.307 at relieving."
        ),
    )


def co2_triple_point() -> dict:
    """The dry-ice threshold: below 5.18 bar CO2 has no liquid phase."""
    res = eos.co2_phase(
        T=quantity(CO2_TRIPLE_POINT_K, "K"),
        P=quantity(CO2_TRIPLE_POINT_PA, "Pa"),
    )
    return _row(
        "X-301",
        "CO2 triple point 216.6 K / 5.18 bar (dry-ice threshold)",
        "eos.co2_phase",
        inputs={
            "T": {"value": CO2_TRIPLE_POINT_K, "unit": "K"},
            "P": {"value": CO2_TRIPLE_POINT_PA, "unit": "Pa"},
        },
        res=res,
        note=(
            "any dense-phase discharge below 5.18 bar crosses the sublimation line and "
            "deposits solid CO2 in the tailpipe, the device outlet and the flare tip. "
            "That is why X-301 is not routed to the LP flare."
        ),
    )


# --------------------------------------------------------------------------------------
# 4. Detection and layout philosophy (no azoth id -- declared, not calculated)
# --------------------------------------------------------------------------------------


def detection_philosophy() -> dict:
    """The HAZ-58 design response.  No azoth id covers any of it; it is a specification.

    The screening distances set the *CFD scope*, not the layout: 31.9 m to LFL on the
    package's 6.35 mm hole and 139.0 m on a 25 mm hole.  UV/IR flame detection is the
    primary protection because the flame is nearly invisible; H2 point detection goes high
    (buoyant) in every enclosure; CO2 detection goes low (denser than air).
    """
    return {
        "tag": "V-304 / analyser house / compressor enclosure / PSA valve skid",
        "case": "HAZ-58 detection and layout philosophy (no new calculation)",
        "calc_id": "none (specification)",
        "verification": "n/a -- specification, not a calculation",
        "warnings": [],
        "inputs": {},
        "outputs": {
            "h2_detection": {"value": "point detectors at the high point of every enclosure and along the 70 barg export line; 1oo2 voting", "unit": None},
            "flame_detection": {"value": "UV/IR flame detectors covering the invisible H2 flame (NFPA 2 visible-indicator requirement); not a radiation contour", "unit": None},
            "co2_detection": {"value": "point detectors low in the CO2 compressor enclosure, suction-drum area and analyser house, ventilation drawn from the bottom", "unit": None},
            "ventilation": {"value": "mechanical ventilation with H2 high-point and CO2 low-point extraction; permeation basis for gaskets and polymers", "unit": None},
            "hazardous_area": {"value": "IEC 60079 zone 2 for the enclosures, zone 1 at the compressor seals and PSA valve skid; bonding and grounding for a 0.017 mJ minimum ignition energy", "unit": None},
            "exclusion_zone_basis": {"value": "CFD dispersion with a buoyancy-aware model; the 31.9 m and 139.0 m Gaussian contours are the scope envelope, not the zone", "unit": None},
            "cfd_scope": {"value": "6.35 mm and 25 mm holes at 71 bara, D5 and F2 stability, enclosure and open configurations, detonable 18-59 vol% envelope, ignition-probability screen", "unit": None},
        },
        "note": (
            "The design envelope is the detonable 18-59 vol% cloud at 0.017 mJ, which no "
            "azoth model covers. Radiation is not the H2 design parameter: the flame is "
            "nearly invisible, so detection is the protection and CFD is the layout route."
        ),
        "script": "model/safety_consequence.py",
    }


# --------------------------------------------------------------------------------------
# helpers
# --------------------------------------------------------------------------------------


def _plain(obj):
    """A result as JSON-shaped data: no pint Quantity and no dataclass survives.

    ``Result.to_dict`` leaves a dimensioned field as the ``pint`` quantity it is, which
    ``json.dumps`` refuses.  This walk converts a quantity to ``{"value": float,
    "unit": "W/m**2"}`` in its own unit, a dataclass to its fields, an enum to its value,
    and anything already JSON-shaped unchanged.  Recursive because the quantities that
    break the writer are the nested ones -- a sterile-radius row, a target-flux row, a
    warning -- not the scalars.
    """
    if hasattr(obj, "magnitude") and hasattr(obj, "units"):
        try:
            unit = f"{obj.units:~P}"
        except Exception:  # pragma: no cover - a registry without the format spec
            unit = str(obj.units)
        return {"value": float(obj.magnitude), "unit": unit}
    if isinstance(obj, Mapping):
        return {str(key): _plain(value) for key, value in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_plain(value) for value in obj]
    if dataclasses.is_dataclass(obj) and not isinstance(obj, type):
        return {
            field.name: _plain(getattr(obj, field.name))
            for field in dataclasses.fields(obj)
        }
    if isinstance(obj, Enum):
        return obj.value
    if isinstance(obj, (str, int, float, bool)) or obj is None:
        return obj
    return str(obj)


def _warning_codes(warnings) -> list[str]:
    """The port's warning codes as plain strings, in the order it reported them."""
    codes: list[str] = []
    for warning in warnings or ():
        code = getattr(warning, "code", None)
        codes.append(getattr(code, "value", str(code)) if code is not None else str(warning))
    return codes


def _row(tag: str, case: str, calc_id: str, inputs: dict, res, note: str = "") -> dict:
    """One result row, every value JSON-shaped before it reaches ``json.dumps``."""
    payload = res if isinstance(res, dict) else res.to_dict()
    row = {
        "tag": tag,
        "case": case,
        "calc_id": calc_id,
        "verification": "partially_verified (screening value, not a design deliverable)",
        "warnings": _warning_codes(payload.get("warnings")),
        "assumptions": _plain(list(payload.get("assumptions") or ())),
        "inputs": inputs,
        "outputs": {
            key: _plain(value)
            for key, value in payload.items()
            if key not in ("assumptions", "warnings", "provenance")
        },
        "note": note,
        "script": "model/safety_consequence.py",
    }
    if payload.get("provenance") is not None:
        row["provenance"] = _plain(payload["provenance"])
    return row


def main() -> None:
    rows: list[dict] = []
    rows.append(flare_radiation(100.0))
    rows.append(flare_radiation(30.0))

    h2_small = h2_release(H2_HOLE_6_35_FRACTION, "6.35 mm hole on the 71 bara H2 export line")
    h2_large = h2_release(H2_HOLE_25_FRACTION, "25 mm hole on the 71 bara H2 export line")
    rows += [h2_small, h2_large]
    rows.append(h2_dispersion(0.116855, "H2 plume to LFL, 6.35 mm hole, 2 m/s, Pasquill D"))
    rows.append(h2_dispersion(1.811341, "H2 plume to LFL, 25 mm hole, 2 m/s, Pasquill D"))

    rows.append(co2_state(CO2_EXPORT_PA, "CO2 export state, 111 bara / 293.15 K"))
    rows.append(co2_state(CO2_RELIEVING_PA, "CO2 relieving state, 134.2 bara / 293.15 K"))
    rows.append(co2_triple_point())
    rows.append(detection_philosophy())

    payload = {
        "schema": "azoth-feed09/consequence-results/2",
        "case": "AZ-FEED-09",
        "module": "model/safety_consequence.py",
        "basis": "model/feed09_basis.json (frozen) + hazop/worksheet.json HAZ-55/HAZ-58",
        "screening_statement": (
            "process.gas_dispersion and process.api537_flare_flame_model are SCREENING. "
            "The Gaussian plume has no buoyant-rise term and cannot represent a detonable "
            "H2 cloud; the API 537 point source with a 30 m stack returns zero sterile "
            "radii at 163.9 MW, which is a model property, not a plot-boundary result. "
            "Layout and detector placement need CFD with a buoyancy-aware model plus "
            "UV/IR detection and must not be read off these distances."
        ),
        "headline": (
            "flare: 163.9 MW, 51.6 m/s tip velocity, 198.8 W/m2 at 100 m, sterile radii "
            "0 m at 1.58-9.46 kW/m2; H2: 0.117 kg/s -> 31.9 m to LFL, 1.811 kg/s -> "
            "139.0 m to LFL (both SCREENING)."
        ),
        "rows": rows,
        "open_items": [
            "A 25 mm H2 hole releases 1.811 kg/s and puts the screening LFL contour at 139.0 m: the FEED hole-size spectrum is not yet frozen.",
            "The flare point source returns zero sterile radii at this duty; a multi-point/CFD flare assessment and a stack height decision are FEED deliverables.",
            "No azoth id covers detonation, confined explosion, ignition probability, embrittlement or permeation; the CFD study and the B31.12 assessment carry those.",
            "eos.co2_phase resolves only the gas-like root; the dense phase is carried by eos.co2_srk_density throughout.",
        ],
    }
    path = Path(__file__).with_name("consequence_results.json")
    path.write_text(json.dumps(payload, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    print(f"wrote {path} ({len(rows)} rows)")


if __name__ == "__main__":
    main()
