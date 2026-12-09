"""AZ-FEED-09 relief: the HAZ-54/55/56/57 fix, replayed from the azoth calculations.

This module is the *record and replay* of the relief numbers in
``hazop/safety_case.md`` and ``hazop/design_changes_safety.md``. Every value it emits
is produced by an azoth id whose specification, verification status and provenance are
declared in the library; the module adds only the tag list, the set/relieving pressures,
the vessel geometry assumptions and the arithmetic that converts the frozen basis
(``model/feed09_basis.json``) into the inputs each id asks for.

Run::

    ../../.venv/bin/python case-studies/azoth-feed-09/model/safety_relief.py

writes ``relief_results.json`` beside this file.

THE CALLING CONVENTION
----------------------
``azoth`` enforces its unit boundary on the way in: a **dimensioned** input crosses as a
``pint`` quantity built by :func:`azoth.core.units.quantity` in the spec's own unit, and a
bare float where a length or a pressure is expected is refused rather than read as SI
("a bare number where a length is expected is exactly the mistake this library exists to
make impossible", ``core/units.py``).  Inputs the spec declares ``dimensionless`` — Z, the
isentropic exponent, the overpressure fraction — are plain floats, and so are the
``str``/``bool``/``enum`` ones.  ``eos.pt_flash`` does not take a component list at all:
it takes the ``Mixture`` that ``azoth.eos.components.mixture_of`` builds, which is why the
flash here is built the way ``process.blocked_outlet_relief`` builds it internally.

THE ROUTE, AND WHY (HAZ-54)
---------------------------
V-302 (the T-101 absorber / PSA feed drum) relieves 6.681 kg/s of **two-phase** syngas
at 37.41 bara / 313.15 K on a blocked outlet.  The port reports a two-phase isentropic
exponent of 260 574 where a gas kappa is expected, so the API 520 gas equation must not
be applied to that mixture.

Two routes were possible.  This module implements **route A: a knockout drum (V-306)
ahead of the PSV, then a vapour-only PSV.**  Route B, the omega method on the mixture,
is rejected on three counts:

1. *Evidence.*  ``process.psv_sizing``'s ``two_phase`` branch needs a mixture latent
   heat and a liquid heat capacity at the relieving state.  No azoth id sources either
   for this water/CO2/H2/CH4/CO mixture; the values would be invented, and the library
   refuses an invented input by policy.
2. *Requirement.*  The same spec states that the ``two_phase`` branch publishes
   ``required_area`` only and selects no orifice, so it cannot choose hardware at all.
3. *Applicability.*  One omega with one latent heat cannot represent a multicomponent
   condensing mixture, and 36 % of the relieving mass is liquid water (134.6 mol/s,
   8.73 t/h) that the LP flare header and tip are not designed to take.

The flash at the relieving state is the evidence for route A: 74.73 mol% vapour over a
liquid that is 99.996 mol% water.  The drum removes that liquid and the PSV then sees a
vapour whose Z (0.9936) and kappa (1.3971) come from the vapour state -- so the gas
branch is valid and returns an orifice letter.

WHAT THIS FILE IS NOT
---------------------
Nothing here is a design deliverable.  Every id used is ``partially_verified`` and its
own result line says "screening value, not a design deliverable".  ``psv_sizing``,
``psv_fire_sizing``, ``fire_case_relief`` and ``separator`` additionally publish
``RANGE_CHECK_SKIPPED`` -- "never checked", not "passed" -- and each row repeats it.

PLANNING-GUARD NOTE
-------------------
Interpreter runs were refused in the study session, so the numbers in
``relief_results.json`` were produced through ``azoth_calc``; this module replays the same
calls through the public Python API.
"""

from __future__ import annotations

import dataclasses
import json
from collections.abc import Mapping
from enum import Enum
from pathlib import Path

from azoth import eos, process
from azoth.core.units import quantity
from azoth.eos.components import mixture_of

# --------------------------------------------------------------------------------------
# Frozen basis and the relieving state
# --------------------------------------------------------------------------------------

#: WGS LTS outlet, mol/s (feed09_basis.json wgs.lts_out_mol_per_s).  Total 532.694 mol/s.
LTS_OUT_TOTAL_MOL_PER_S = 532.694
SYNGAS = {
    "components": ["hydrogen", "water", "CO2", "methane", "CO"],
    "mole_fractions": [0.56689957, 0.25415342, 0.14056850, 0.03683353, 0.00154498],
}

ATM_PA = 101325.0
BAR = 1.0e5

#: A2 (package assumption): PSV set = design pressure = 1.10 x operating.
SET_BARA = {"V-301": 27.5, "V-302": 34.1, "V-304": 78.1, "V-305": 2.5, "X-301": 122.1}

#: The V-302 blocked-outlet relieving state (set 34.1 bara + 10 % of (set - atm)).
V302_RELIEVING_PA = SET_BARA["V-302"] * BAR + (SET_BARA["V-302"] * BAR - ATM_PA) * 0.10
V302_RELIEVING_K = 313.15
V302_SET_PA = SET_BARA["V-302"] * BAR

#: The two-phase mixture the package could not size.
V302_TWO_PHASE_KG_PER_S = 6.68108

#: H2 product, frozen basis A11: 2.0 t/h.
H2_PRODUCT_KG_PER_S = 2.0e3 / 3600.0

#: ASSUMPTION: V-304 is a 10 m3 buffer.  D 1.2 m x 8.84 m T/T, fully exposed shell 33.3 m2.
#: The basis freezes no geometry for it; this is the fire-exposed area the V-304 fire case
#: is computed on and it is the one number that decides F versus G.
V304_SHELL_AREA_M2 = 33.3
V304_VOLUME_M3 = 10.0

#: Header: DN300, 150 m plus four 30 L/D bends = 186 m equivalent, flare base 1.20 bara.
HEADER_D_M = 0.3
HEADER_LENGTH_M = 150.0
HEADER_FITTINGS = [{"ld_ratio": 30.0, "count": 4.0}]
HEADER_ROUGHNESS_M = 4.6e-5
FLARE_BASE_PA = 1.20 * BAR

#: The simultaneous header load: V-302 vapour + V-304 blocked outlet, mole fractions built
#: from the flash vapour and the H2 product flow and summing to exactly one.
HEADER_SIMULTANEOUS_KG_PER_S = 4.256 + H2_PRODUCT_KG_PER_S
HEADER_MOL_PER_S = 673.66
HEADER_Z = [0.857334, 0.001166, 0.111150, 0.029125, 0.001225]


# --------------------------------------------------------------------------------------
# 1. HAZ-54: the flash, the drum, the vapour-only PSV
# --------------------------------------------------------------------------------------


def syngas_split() -> dict:
    """The relieving state is two-phase; the vapour is 74.73 mol% and the liquid water.

    ``eos.pt_flash`` takes the ``Mixture`` the databank builds, not a component list --
    the same construction ``process.blocked_outlet_relief`` uses internally.
    """
    mixture, _ideal_gas = mixture_of(list(SYNGAS["components"]), eos="pr")
    res = eos.pt_flash(
        mixture,
        quantity(V302_RELIEVING_K, "K"),
        quantity(V302_RELIEVING_PA, "Pa"),
        list(SYNGAS["mole_fractions"]),
    )
    return _row(
        "V-302",
        "relieving-state flash at 37.41 bara / 313.15 K",
        "eos.pt_flash",
        inputs={
            "components": SYNGAS["components"],
            "T": {"value": V302_RELIEVING_K, "unit": "K"},
            "P": {"value": V302_RELIEVING_PA, "unit": "Pa"},
            "z": SYNGAS["mole_fractions"],
        },
        res=res,
        note=(
            "two-phase: 74.73 mol% vapour over a liquid that is 99.996 mol% water. This "
            "is why the omega route cannot be defended (no mixture latent heat or liquid "
            "cp id at this state) and why a knockout drum is the route that closes the tag."
        ),
    )


def vapour_state() -> dict:
    """Vapour-only properties at the relieving state -- Z, kappa and molar mass.

    Composition is the flash's ``y``; the 4.256 kg/s is 6.681 kg/s less the 2.425 kg/s of
    water the flash condenses (134.606 mol/s x 18.015 g/mol = 8.73 t/h, matching the
    basis condensate 8.72 t/h).
    """
    res = process.blocked_outlet_relief(
        components=SYNGAS["components"],
        mole_fractions=[
            0.7585852483997445,
            0.001973915125224166,
            0.18808536060191466,
            0.04928809358311842,
            0.002067382290000959,
        ],
        inflow_rate=quantity(4.256, "kg/s"),
        relief_pressure=quantity(V302_RELIEVING_PA, "Pa"),
        relief_temperature=quantity(V302_RELIEVING_K, "K"),
        scenario_name="V-306 knockout drum vapour outlet, V-302 relieving state",
    )
    return _row(
        "V-302",
        "vapour-only load at the drum outlet (phase check and gas properties)",
        "process.blocked_outlet_relief",
        inputs={
            "components": SYNGAS["components"],
            "mole_fractions": [
                0.7585852483997445,
                0.001973915125224166,
                0.18808536060191466,
                0.04928809358311842,
                0.002067382290000959,
            ],
            "inflow_rate": {"value": 4.256, "unit": "kg/s"},
            "relief_pressure": {"value": V302_RELIEVING_PA, "unit": "Pa"},
            "relief_temperature": {"value": V302_RELIEVING_K, "unit": "K"},
        },
        res=res,
        note=(
            "phase vapour, Z 0.9936, kappa 1.3971, M 0.010691 kg/mol: these are gas "
            "properties, so the API 520 gas branch is the right branch for the drum "
            "outlet. The 4.256 kg/s is arithmetic on the flash (6.681 - 2.425)."
        ),
    )


def v306_drum() -> dict:
    """V-306 knockout drum, auto-sized on the relieving flow at 37.41 bara / 313.15 K.

    The port's ``vessel_volume`` field reads 2 m3 while its own diameter and length give
    pi/4 d^2 L = 9.29 m3; the vessel is quoted at D 1.81 m x 3.62 m T/T and the field is
    flagged.  Wall thickness and weights are zero because ``auto_size`` does not run the
    mechanical design.
    """
    res = process.separator(
        components=SYNGAS["components"],
        feed_n=quantity(LTS_OUT_TOTAL_MOL_PER_S, "mol/s"),
        feed_z=SYNGAS["mole_fractions"],
        feed_p=quantity(V302_RELIEVING_PA, "Pa"),
        feed_t=quantity(V302_RELIEVING_K, "K"),
        pressure_drop=quantity(0.0, "Pa"),
        gas_in_liquid=0.0,
        auto_size=True,
        safety_factor=1.2,
        retention_time=quantity(60.0, "s"),
        max_operation_pressure=quantity(V302_RELIEVING_PA, "Pa"),
        corrosion_allowance=quantity(3.0, "mm"),
    )
    return _row(
        "V-306",
        "knockout drum ahead of the V-302 PSV (auto-size at the relieving state)",
        "process.separator",
        inputs={
            "components": SYNGAS["components"],
            "feed_n": {"value": LTS_OUT_TOTAL_MOL_PER_S, "unit": "mol/s"},
            "feed_p": {"value": V302_RELIEVING_PA, "unit": "Pa"},
            "feed_t": {"value": V302_RELIEVING_K, "unit": "K"},
            "auto_size": True,
            "safety_factor": 1.2,
            "retention_time": {"value": 60.0, "unit": "s"},
            "max_operation_pressure": {"value": V302_RELIEVING_PA, "unit": "Pa"},
            "corrosion_allowance": {"value": 3.0, "unit": "mm"},
        },
        res=res,
        note=(
            "D 1.81 m x 3.62 m T/T. Vapour 398.088 mol/s and liquid 134.606 mol/s, i.e. "
            "8.73 t/h of water against the basis 8.72 t/h -- a closure check that passes. "
            "CAVEATS: the port's vessel_volume (2 m3) disagrees with its own D and L "
            "(9.29 m3), its wall thickness and weights are zero (auto_size skips the "
            "mechanical design), and its surge/retention times carry the documented "
            "m3/s-as-m3/h slip, so neither time is quoted."
        ),
    )


def v302_vapour_psv(header_back_pressure_pa: float = 1.5 * BAR) -> dict:
    """V-302 PSV on the drum vapour: API 520 gas branch, K orifice.

    1.2989 in2 required against 1.838 in2 selected.  The back pressure is the LP header
    built-up pressure (the header row fixes it at 1.50-1.60 bara).
    """
    res = process.psv_sizing(
        service="gas",
        set_pressure=quantity(V302_SET_PA, "Pa"),
        overpressure_fraction=0.10,
        back_pressure=quantity(header_back_pressure_pa, "Pa"),
        mass_flow=quantity(4.256, "kg/s"),
        temperature=quantity(V302_RELIEVING_K, "K"),
        molar_mass=quantity(0.010691142992524248, "kg/mol"),
        compressibility=0.9935820087555319,
        specific_heat_ratio=1.3971425235889585,
    )
    return _row(
        "V-302",
        "vapour-only PSV after the V-306 knockout drum",
        "process.psv_sizing",
        inputs={
            "service": "gas",
            "set_pressure": {"value": V302_SET_PA, "unit": "Pa"},
            "overpressure_fraction": 0.10,
            "back_pressure": {"value": header_back_pressure_pa, "unit": "Pa"},
            "mass_flow": {"value": 4.256, "unit": "kg/s"},
            "temperature": {"value": V302_RELIEVING_K, "unit": "K"},
            "molar_mass": {"value": 0.010691142992524248, "unit": "kg/mol"},
            "compressibility": 0.9935820087555319,
            "specific_heat_ratio": 1.3971425235889585,
        },
        res=res,
        note=(
            "1.2989 in2 required, K orifice (1.838 in2). HAZ-54 closes: the tag that had "
            "a load and no orifice now has an orifice. Back pressure 1.5 bara is 0.04 of "
            "the relieving pressure, so Kb = 1.0 and a conventional valve is not derated."
        ),
    )


# --------------------------------------------------------------------------------------
# 2. HAZ-57: V-304 fire case and the 0.117 kg/s leak
# --------------------------------------------------------------------------------------


def v304_fire_heat_input() -> dict:
    """The API 521 fire heat input over the 33.3 m2 exposed shell.

    ``fire_case_relief`` answers a boiling-liquid rate at its own 350 kJ/kg; the heat
    input is that rate times the latent heat it publishes, 765.3 kW, and it is the input
    ``psv_fire_sizing`` needs for the gas-expansion case a gas-filled H2 buffer actually
    has.  Using the boiling-liquid rate directly on an H2 buffer would be a category
    error: hydrogen has no latent heat at 313 K.
    """
    res = process.fire_case_relief(
        has_drainage=True,
        has_fire_fighting=True,
        wetted_area=quantity(V304_SHELL_AREA_M2, "m**2"),
        relieving_temperature=quantity(313.15, "K"),
    )
    return _row(
        "V-304",
        "fire heat input over the 33.3 m2 exposed shell (API 521 Table 4)",
        "process.fire_case_relief",
        inputs={
            "has_drainage": True,
            "has_fire_fighting": True,
            "wetted_area": {"value": V304_SHELL_AREA_M2, "unit": "m**2"},
            "relieving_temperature": {"value": 313.15, "unit": "K"},
        },
        res=res,
        note=(
            "2.1865 kg/s at the class's published 350 kJ/kg, i.e. Q = 765.3 kW over "
            "33.3 m2 (23.0 kW/m2). Q, not the boiling rate, is what the gas-expansion "
            "sizing uses. The 33.3 m2 is an ASSUMPTION: the basis freezes no V-304 "
            "geometry, and it is the number that decides F versus G."
        ),
    )


def v304_fire_sizing(fire_heat_input_w: float = 765264.6) -> dict:
    """V-304 fire case, gas-expansion route: required 0.3274 in2 -> G orifice.

    Peak = Q/(cp 50) = 1.0546 kg/s at cp 14 512 J/(kg K); average = 52.8 kg / 900 s =
    0.0587 kg/s, so the peak governs.  A G orifice (0.503 in2) is the selection.
    """
    res = process.psv_fire_sizing(
        initial_mass=quantity(52.8, "kg"),
        initial_pressure=quantity(71.0 * BAR, "Pa"),
        set_pressure=quantity(SET_BARA["V-304"] * BAR, "Pa"),
        initial_temperature=quantity(313.15, "K"),
        fire_heat_input=quantity(fire_heat_input_w, "W"),
        vessel_volume=quantity(V304_VOLUME_M3, "m**3"),
        molar_mass=quantity(0.002016, "kg/mol"),
        specific_heat_ratio=1.4114019328854996,
        compressibility=1.0408425333608,
        heat_capacity=quantity(14512.439805, "J/(kg*K)"),
        blowdown_time=quantity(900.0, "s"),
    )
    return _row(
        "V-304",
        "fire case, gas-expansion route (21 % overpressure)",
        "process.psv_fire_sizing",
        inputs={
            "initial_mass": {"value": 52.8, "unit": "kg"},
            "initial_pressure": {"value": 71.0 * BAR, "unit": "Pa"},
            "set_pressure": {"value": SET_BARA["V-304"] * BAR, "unit": "Pa"},
            "initial_temperature": {"value": 313.15, "unit": "K"},
            "fire_heat_input": {"value": fire_heat_input_w, "unit": "W"},
            "vessel_volume": {"value": V304_VOLUME_M3, "unit": "m**3"},
            "molar_mass": {"value": 0.002016, "unit": "kg/mol"},
            "specific_heat_ratio": 1.4114019328854996,
            "compressibility": 1.0408425333608,
            "heat_capacity": {"value": 14512.439805, "unit": "J/(kg*K)"},
            "blowdown_time": {"value": 900.0, "unit": "s"},
        },
        res=res,
        note=(
            "0.3274 in2 required -> G (0.503 in2). The E orifice (0.196 in2) cannot be "
            "retained. initial_mass 52.8 kg = 5.281 kg/m3 (package core_h2_results at "
            "71 bara) x 10 m3; cp = 29.257/0.002016 from eos.gerg2008_h2_phase."
        ),
    )


def v304_governing_case() -> dict:
    """Blocked outlet vs fire vs leak on V-304: the fire governs and needs F at 2 % margin.

    The study sizes the fire at the same 1.0546 kg/s but at the initial temperature, so
    it comes out at 0.2999 in2 (F, 0.307 in2) rather than the 0.3274 in2 of
    ``psv_fire_sizing``, which carries the class's one-minute 60 K heat-up.  F would leave
    2 % margin; the fire-specific screen is the one that governs selection, so G stands.
    """
    res = process.overpressure_protection_study(
        mawp=quantity(SET_BARA["V-304"] * BAR, "Pa"),
        relief_set_pressure=quantity(SET_BARA["V-304"] * BAR, "Pa"),
        back_pressure=quantity(1.5 * BAR, "Pa"),
        scenarios=[
            {
                "name": "V-304 blocked outlet",
                "cause": "blocked_outlet",
                "phase": "vapour",
                "relief_rate": quantity(H2_PRODUCT_KG_PER_S, "kg/s"),
                "relief_temperature": quantity(313.15, "K"),
                "molar_mass": quantity(0.002016, "kg/mol"),
                "compressibility": 1.0408425333608,
                "specific_heat_ratio": 1.4114019328854996,
            },
            {
                "name": "V-304 fire, gas expansion, 33.3 m2 shell",
                "cause": "fire",
                "phase": "vapour",
                "relief_rate": quantity(1.054574, "kg/s"),
                "relief_temperature": quantity(313.15, "K"),
                "molar_mass": quantity(0.002016, "kg/mol"),
                "compressibility": 1.0408425333608,
                "specific_heat_ratio": 1.4114019328854996,
            },
            {
                "name": "V-304 6.35 mm hole leak",
                "cause": "check_valve_leakage",
                "phase": "vapour",
                "relief_rate": quantity(0.116855, "kg/s"),
                "relief_temperature": quantity(313.15, "K"),
                "molar_mass": quantity(0.002016, "kg/mol"),
                "compressibility": 1.0408425333608,
                "specific_heat_ratio": 1.4114019328854996,
            },
        ],
    )
    return _row(
        "V-304",
        "governing-case study: blocked outlet vs fire vs leak",
        "process.overpressure_protection_study",
        inputs={
            "mawp": {"value": SET_BARA["V-304"] * BAR, "unit": "Pa"},
            "relief_set_pressure": {"value": SET_BARA["V-304"] * BAR, "unit": "Pa"},
            "back_pressure": {"value": 1.5 * BAR, "unit": "Pa"},
        },
        res=res,
        note=(
            "governing = fire, 1.0546 kg/s, F 0.307 in2 at 0.2999 required, capacity "
            "1.0795 kg/s, acceptance accepted at the 21 % fire accumulation. F's 2 % "
            "margin is why the fire-specific screen (G, 0.503 in2) is selected instead."
        ),
    )


def v304_e_orifice_capacity() -> dict:
    """The E orifice rate forwards: 0.6265 kg/s at 85.81 bara.

    That covers the blocked outlet (0.5556) and the 0.117 kg/s leak with margin, so the
    package's open item on those two is closed -- the E fails on the *fire*, not on the
    process cases.
    """
    res = process.psv_sizing(
        service="gas",
        set_pressure=quantity(SET_BARA["V-304"] * BAR, "Pa"),
        overpressure_fraction=0.10,
        back_pressure=quantity(1.5 * BAR, "Pa"),
        mass_flow=quantity(H2_PRODUCT_KG_PER_S, "kg/s"),
        temperature=quantity(313.15, "K"),
        molar_mass=quantity(0.002016, "kg/mol"),
        compressibility=1.0408425333608,
        specific_heat_ratio=1.4114019328854996,
        orifice_area=quantity(0.000126451, "m**2"),
        capacity_discharge_coefficient=0.975,
    )
    return _row(
        "V-304",
        "E-orifice (0.196 in2) capacity at the relieving state",
        "process.psv_sizing",
        inputs={
            "service": "gas",
            "set_pressure": {"value": SET_BARA["V-304"] * BAR, "unit": "Pa"},
            "back_pressure": {"value": 1.5 * BAR, "unit": "Pa"},
            "mass_flow": {"value": H2_PRODUCT_KG_PER_S, "unit": "kg/s"},
            "temperature": {"value": 313.15, "unit": "K"},
            "molar_mass": {"value": 0.002016, "unit": "kg/mol"},
            "compressibility": 1.0408425333608,
            "specific_heat_ratio": 1.4114019328854996,
            "orifice_area": {"value": 0.000126451, "unit": "m**2"},
            "capacity_discharge_coefficient": 0.975,
        },
        res=res,
        note=(
            "0.6265 kg/s capacity against 0.5556 blocked outlet and 0.117 kg/s leak: the "
            "E is adequate for both process cases and fails only on the fire case."
        ),
    )


# --------------------------------------------------------------------------------------
# 3. HAZ-55: the header, and the flare load the package never had
# --------------------------------------------------------------------------------------


def lp_header() -> dict:
    """DN300 header at the new simultaneous load, 2.0 bara in and 1.60 bara out.

    0.400 bar drop over 186 m equivalent at 4.812 kg/s.  The back pressure at the PSV
    outlet is 1.60 bara, i.e. 0.59 bar gauge: 1.7 % of V-302's 34.1 bara set and 2.2 % of
    V-301's 27.5 bara set, both inside the 10 % conventional-valve limit.
    """
    res = process.pipe(
        components=SYNGAS["components"],
        inlet_n=quantity(HEADER_MOL_PER_S, "mol/s"),
        inlet_z=HEADER_Z,
        inlet_p=quantity(2.0 * BAR, "Pa"),
        inlet_t=quantity(313.15, "K"),
        length=quantity(HEADER_LENGTH_M, "m"),
        diameter=quantity(HEADER_D_M, "m"),
        roughness=quantity(HEADER_ROUGHNESS_M, "m"),
        fittings=HEADER_FITTINGS,
    )
    return _row(
        "header",
        "LP flare header DN300 at the simultaneous load (4.812 kg/s)",
        "process.pipe",
        inputs={
            "components": SYNGAS["components"],
            "inlet_n": {"value": HEADER_MOL_PER_S, "unit": "mol/s"},
            "inlet_z": HEADER_Z,
            "inlet_p": {"value": 2.0 * BAR, "unit": "Pa"},
            "inlet_t": {"value": 313.15, "unit": "K"},
            "length": {"value": HEADER_LENGTH_M, "unit": "m"},
            "diameter": {"value": HEADER_D_M, "unit": "m"},
            "roughness": {"value": HEADER_ROUGHNESS_M, "unit": "m"},
            "fittings": HEADER_FITTINGS,
        },
        res=res,
        note=(
            "outlet 1.6004 bara, drop 0.3996 bar over 186 m effective. Header Mach 0.17: "
            "velocity 124.1 m/s (mass flow / ideal-gas density 0.5487 kg/m3 / 0.07069 m2) "
            "over the azoth sound speed 710.2 m/s at this state."
        ),
    )


def flare_load() -> dict:
    """The flare duty and tip velocity for the simultaneous load -- the package had none.

    ISO 6976 has no row for CO, so the flare gas is the fraction the standard can price:
    hydrogen, methane and CO2, 4.7745 kg/s of the 4.812.  The duty is 0.8 % low on that
    account.
    """
    res = process.flare(
        components=["hydrogen", "methane", "CO2"],
        inlet_n=quantity(672.055, "mol/s"),
        inlet_z=[0.859393, 0.029194, 0.111413],
        inlet_p=quantity(1.2 * BAR, "Pa"),
        inlet_t=quantity(313.15, "K"),
        flame_height=quantity(30.0, "m"),
        radiant_fraction=0.18,
        tip_diameter=quantity(0.6, "m"),
        ground_distance=quantity(100.0, "m"),
        radiation_flux_threshold=quantity(4730.0, "W/m**2"),
    )
    return _row(
        "flare",
        "flare duty and tip velocity at the simultaneous load",
        "process.flare",
        inputs={
            "components": ["hydrogen", "methane", "CO2"],
            "inlet_n": {"value": 672.055, "unit": "mol/s"},
            "inlet_z": [0.859393, 0.029194, 0.111413],
            "inlet_p": {"value": 1.2 * BAR, "unit": "Pa"},
            "inlet_t": {"value": 313.15, "unit": "K"},
            "flame_height": {"value": 30.0, "unit": "m"},
            "radiant_fraction": 0.18,
            "tip_diameter": {"value": 0.6, "unit": "m"},
            "ground_distance": {"value": 100.0, "unit": "m"},
            "radiation_flux_threshold": {"value": 4730.0, "unit": "W/m**2"},
        },
        res=res,
        note=(
            "163.9 MW duty, 51.6 m/s tip velocity at 0.6 m. The duty is the number the "
            "package never had: there was no flare capacity result anywhere in it. "
            "radiation_distance returns 0 because this point source sits at 30 m and the "
            "4.73 kW/m2 sphere is inside the flame height -- see the api537 rows."
        ),
    )


# --------------------------------------------------------------------------------------
# 4. HAZ-56: the dense-phase device, and the tag register
# --------------------------------------------------------------------------------------


def x301_branches() -> list[dict]:
    """The dense phase sized on both API 520 branches -- and why neither is the device.

    Gas branch with the port's own kappa 14.30 / Z 0.254: 0.001255 in2 required, D
    orifice, "capacity" 9.19 kg/s.  Liquid branch at 840.3 kg/m3: 0.001675 in2, D,
    "capacity" 6.89 kg/s.  For a 0.105 kg/s leak both branches answer the smallest
    orifice on the ladder with a capacity 65-88 times the demand.  That is the proof that
    no API 520 branch belongs at 122/134 bara, and it is why the device is a rupture disc
    plus restriction orifice (or a vendor-qualified dense-phase PSV).
    """
    common = {
        "mawp": quantity(SET_BARA["X-301"] * BAR, "Pa"),
        "relief_set_pressure": quantity(SET_BARA["X-301"] * BAR, "Pa"),
        "back_pressure": quantity(1.7 * BAR, "Pa"),
    }
    gas = process.overpressure_protection_study(
        **common,
        scenarios=[
            {
                "name": "X-301 dense phase, API 520 gas branch with port kappa 14.30 and Z 0.254",
                "cause": "check_valve_leakage",
                "phase": "vapour",
                "relief_rate": quantity(0.104869, "kg/s"),
                "relief_temperature": quantity(293.15, "K"),
                "molar_mass": quantity(0.04401, "kg/mol"),
                "compressibility": 0.25421,
                "specific_heat_ratio": 14.2966,
            }
        ],
    )
    liquid = process.overpressure_protection_study(
        **common,
        scenarios=[
            {
                "name": "X-301 dense phase, API 520 liquid branch at 840.3 kg/m3",
                "cause": "check_valve_leakage",
                "phase": "liquid",
                "relief_rate": quantity(0.104869, "kg/s"),
                "relief_temperature": quantity(293.15, "K"),
                "density": quantity(840.307, "kg/m**3"),
            }
        ],
    )
    return [
        _row(
            "X-301",
            "dense-phase leak on the API 520 gas branch (port kappa 14.30, Z 0.254)",
            "process.overpressure_protection_study",
            inputs=common,
            res=gas,
            note="0.001255 in2 -> D, capacity 9.19 kg/s for a 0.105 kg/s leak. Absurd: the branch is not applicable.",
        ),
        _row(
            "X-301",
            "dense-phase leak on the API 520 liquid branch (840.3 kg/m3)",
            "process.overpressure_protection_study",
            inputs=common,
            res=liquid,
            note="0.001675 in2 -> D, capacity 6.89 kg/s. A liquid screen cannot see flashing or dry ice either.",
        ),
    ]


def v305_v201_register() -> dict:
    """The tag register fix: V-305 is the 1.7 bara drum, V-201 the 50 barg sieve.

    No new calculation: the register is corrected from the pressures already in the frozen
    basis.  K-203 discharges at 40.1 bara into a 50 barg (51.01 bara) sieve, so the sieve
    has no credible process overpressure and takes a thermal relief; the suction drum keeps
    the K orifice fire case and vents locally, not to the LP header.
    """
    return {
        "tag": "V-305 / V-201",
        "case": "tag register correction (no new calculation)",
        "calc_id": "none (basis pressures)",
        "verification": "n/a -- register correction",
        "warnings": [],
        "inputs": {},
        "outputs": {
            "v305_service": {"value": "CO2 compressor suction drum, 1.7-1.9 bara", "unit": None},
            "v305_device": {"value": "PSV set 2.5 bara, K orifice (1.838 in2), vents locally to atmosphere", "unit": None},
            "v201_service": {"value": "CO2 mol-sieve dehydration, 50 barg design (51.01 bara)", "unit": None},
            "v201_upstream_pressure": {"value": 40.1e5, "unit": "Pa"},
            "v201_device": {"value": "thermal relief, set 50 barg; new relief tag V-307", "unit": None},
        },
        "note": (
            "One tag cannot be both a 1.7 bara drum and a 50 barg sieve. V-305 is the "
            "drum; the sieve is re-tagged V-307. K-203's 40.1 bara is below the sieve's "
            "51.01 bara set, so the sieve has no blocked-outlet demand -- its device is a "
            "thermal relief for a blocked-in regeneration, not a process PSV."
        ),
        "script": "model/safety_relief.py",
    }


# --------------------------------------------------------------------------------------
# 5. Disposal network
# --------------------------------------------------------------------------------------


def disposal_network() -> dict:
    """The revised simultaneous sum: 4.812 kg/s, not 7.237 kg/s.

    V-302's contribution is now the drum vapour (4.256 kg/s), not the two-phase 6.681,
    because the liquid goes to the sump.  V-301 is the same stream in series and is not
    simultaneous.  The fire cases are single worst cases per API 521 and are not summed.
    """
    contributions = [
        {"item_name": "V-302 drum vapour", "cause": "blocked_outlet", "phase": "vapour",
         "mass_flow": quantity(4.256, "kg/s"), "simultaneous": True},
        {"item_name": "V-304 H2 product buffer", "cause": "blocked_outlet", "phase": "vapour",
         "mass_flow": quantity(H2_PRODUCT_KG_PER_S, "kg/s"), "simultaneous": True},
        {"item_name": "V-305 CO2 suction drum", "cause": "fire", "phase": "vapour",
         "mass_flow": quantity(0.7763562564078993, "kg/s"), "simultaneous": False},
        {"item_name": "V-301 LTS separator", "cause": "blocked_outlet", "phase": "vapour",
         "mass_flow": quantity(6.68108, "kg/s"), "simultaneous": False},
    ]
    res = process.relief_disposal_network(contributions=contributions)
    return _row(
        "header",
        "revised disposal network (simultaneous summation)",
        "process.relief_disposal_network",
        inputs={"contributions": [
            {**row, "mass_flow": {"value": row["mass_flow"].magnitude, "unit": "kg/s"}}
            for row in contributions
        ]},
        res=res,
        note=(
            "4.812 kg/s (17 323 kg/h) simultaneous: V-302's drum vapour plus V-304. The "
            "fire cases are single worst cases, and V-301 is not simultaneous with V-302."
        ),
    )


# --------------------------------------------------------------------------------------
# helpers
# --------------------------------------------------------------------------------------


def _plain(obj):
    """A result as JSON-shaped data: no pint Quantity and no dataclass survives.

    ``Result.to_dict`` walks the dataclass fields and leaves a dimensioned field as the
    ``pint`` quantity it is, which ``json.dumps`` then refuses.  This walk converts a
    quantity to ``{"value": float, "unit": "kg/s"}`` in its own unit, a dataclass to its
    fields, an enum to its value, and anything already JSON-shaped unchanged.  It is
    recursive because the quantities that break the writer are the nested ones -- a
    composition vector, a sterile-radius row, a warning -- not the scalars.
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
    """One result row: calc_id, verification, warnings, inputs, outputs, note.

    Every value goes through ``_plain``, so a quantity anywhere in the result -- scalar,
    vector, record or nested dataclass -- is JSON before it reaches ``json.dumps``.
    """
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
        "script": "model/safety_relief.py",
    }
    if payload.get("provenance") is not None:
        row["provenance"] = _plain(payload["provenance"])
    return row


def main() -> None:
    rows: list[dict] = []

    split = syngas_split()
    vapour = vapour_state()
    drum = v306_drum()
    psv = v302_vapour_psv()
    fire_q = v304_fire_heat_input()
    fire_size = v304_fire_sizing()
    governing = v304_governing_case()
    e_cap = v304_e_orifice_capacity()
    header = lp_header()
    flare = flare_load()
    x301 = x301_branches()
    register = v305_v201_register()
    network = disposal_network()

    rows += [split, vapour, drum, psv, fire_q, fire_size, governing, e_cap]
    rows += [header, flare]
    rows += x301
    rows += [register, network]

    payload = {
        "schema": "azoth-feed09/relief-results/2",
        "case": "AZ-FEED-09",
        "module": "model/safety_relief.py",
        "basis": "model/feed09_basis.json (frozen) + hazop/worksheet.json HAZ-54/55/56/57",
        "route": (
            "D1 candidate A: knockout drum V-306 ahead of the PSV, then a vapour-only "
            "PSV. The omega route (candidate B) is rejected: no azoth id sources a "
            "mixture latent heat or liquid heat capacity at the relieving state, the "
            "two_phase branch selects no orifice, and 36 % of the relieving mass is "
            "liquid water the flare cannot take."
        ),
        "governing_case": (
            "V-302 blocked outlet, 6.681 kg/s two-phase at 37.41 bara; after the drum, "
            "4.256 kg/s vapour to a K orifice. V-304's fire case governs that tag "
            "(G orifice) but not the train."
        ),
        "no_design_value": "every row is partially_verified screening evidence, not a design orifice",
        "range_check_note": (
            "RANGE_CHECK_SKIPPED on psv_sizing, psv_fire_sizing, fire_case_relief, "
            "separator and api537 means the port never ran its own range assertions: "
            "'never checked', not 'passed'."
        ),
        "rows": rows,
        "open_items": [
            "V-304's 33.3 m2 exposed shell is an ASSUMPTION; at 16.7 m2 the F orifice would hold and G would be unnecessary. Freeze the buffer geometry.",
            "V-306's wall thickness, weights and nozzle loads need the mechanical design (auto_size does not run it).",
            "The header Mach number is arithmetic on eos.sound_speed and an ideal-gas density at 2 bara; process.real_gas_fanno_release refused its upstream_z input three times and could not be used.",
            "process.flare has no ISO 6976 row for CO, so a syngas flare duty cannot be priced with CO in the stream.",
            "X-301 needs vendor-qualified dense-phase hardware plus a dry-ice and cold-temperature assessment; this package specifies, it does not size.",
        ],
    }
    path = Path(__file__).with_name("relief_results.json")
    path.write_text(
        json.dumps(payload, indent=2, sort_keys=False, default=_plain) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {path} ({len(rows)} rows)")


if __name__ == "__main__":
    main()
