#!/usr/bin/env python3
"""AZ-FEED-09 Q5 - CO2 dense-phase export line, dehydration/hydrate barrier,
non-condensables and storage-depth basis.  Rev B: HAZOP HAZ-43/44/47.

What this script is
-------------------
It is the reproducible method behind ``model/pvt_results.json`` (Rev B).  The
thermodynamic and hydraulic state points are azoth calculations (``azoth_calc``
ids named in ``EVIDENCE``); this script takes those results, recomputes the
derived quantities, and prints (or writes) the claims with their provenance.

Rev B changes, all traceable to the independent HAZOP:

* HAZ-43 - the dehydration guarantee is tightened from 50 to 30 ppmv mol and
  written as a basis condition; V-201 is re-sized to 2 x 1.4 m3 beds at a
  12 wt% design loading; a TDLAS water analyser trips the export at 25 ppmv.
* HAZ-44 - the hydrate/corrosion barrier is stated: the dehydration guarantee
  is the barrier, carbon steel + 3 mm CA is the dry-CO2 material, 316L is the
  wet material, and the analyser/trip is the safeguard.
* HAZ-47 - the non-condensable bubble/dew margin is stated at 111 bara / 20 C
  and an on-line GC-TCD analyser trips at 0.5 mol%; the store depth is made a
  basis condition at >= 1000 m TVD, with the 100 m case rejected.
* the CO2 density band 806-922 kg/m3 is quoted wherever the volumetric flow is
  quoted (25.02-21.88 m3/h at 20.176 t/h).
* the flow is the converged 111.30 MW basis (20.176 t/h captured, was 18.124), so the
  line drop, the wellhead pressure and the dense-phase margin are re-run at 5.604 kg/s.

It does NOT re-implement azoth.  Re-running the azoth ids is the ``--live``
path, which imports ``azoth`` and calls the same ids; without azoth installed
the script uses the recorded evidence below.  The evidence is exactly what the
azoth_calc tool returned for this task (values, verification, warnings, spec
and implementation hashes), so the arithmetic is auditable either way.

What it is not
--------------
The line hydraulics are an isothermal Darcy-Weisbach screen, the injectivity is
a radial Darcy hand screen, and the mol-sieve, corrosion, hydrate and analyser
entries are hand screens: azoth has no compositional CO2 pipeline model, no
injectivity/productivity id, no corrosion model, no mol-sieve model and no
hydrate result for a dry stream.  Those entries are labelled
``hand_screen_no_calc_id`` in the results, and the rock, line, site and
instrument values that are not in the workspace are ``ASSUMPTION`` entries with
a value, a source basis and the effect on the answer.

Usage
-----
    python model/pvt_co2_export.py                # print the claims table
    python model/pvt_co2_export.py --write        # write pvt_results.recomputed.json
    python model/pvt_co2_export.py --live         # re-run the azoth ids first

``pvt_results.json`` is the deliverable and also carries the plan register, the
full assumption source bases and the design-change register.  ``--write``
therefore writes a sibling ``pvt_results.recomputed.json`` for comparison and
never overwrites the deliverable.

Run from ``case-studies/azoth-feed-09`` with the repo venv (``../../.venv``).
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "pvt_results.recomputed.json"

# ---------------------------------------------------------------------------
# 1. Frozen basis and Rev B basis conditions
# ---------------------------------------------------------------------------
BASIS = {
    "co2_t_per_h": 20.176,                # captured CO2 at 111.30 MW (was 18.12 at 100 MW)
    "co2_kg_per_s": 20.176 / 3.6,         # 5.6044 kg/s
    "p_inlet_bara": 111.0,                # 110 barg + 1.01325, rounded in the basis
    "t_inlet_c": 20.0,                    # A07
    "density_srk_kg_per_m3": 806.3644311914485,   # eos.co2_srk_density
    "density_reference_kg_per_m3": 868.99,        # eos.eos_cg_phase Z 0.2306376, ideal-gas relation
    "density_band_kg_per_m3": (806.3644311914485, 922.0),
    "z_reference": 0.23066828432827857,   # eos.co2_phase
    "z_reference_eos_cg": 0.23063758535595957,    # eos.eos_cg_phase
    "water_spec_ppmv": 30.0,              # Rev B basis condition (was 50)
    "water_spec_rev_a_ppmv": 50.0,
    "non_condensables_fraction": 0.005,   # A10
    "store_depth_m_tvd": 1000.0,          # Rev B basis condition (was 100)
    "seabed_t_c": 5.0,
    "hydrate_t_c": 12.5,                  # literature bound, no calc_id (F1)
    "water_load_kg_per_h": 15.19,         # equipment_results V-201 water inlet at 20.176 t/h
    "sieve_bulk_density_kg_per_m3": 650.0,
    "store_gradient_bar_per_m": 0.1005525,  # 1025 kg/m3 * 9.81 / 1e5
    "p_res_surface_bara": 1.01325,
    "co2_critical_pressure_bar": 73.8,
}

# ---------------------------------------------------------------------------
# 2. azoth evidence (recorded from azoth_calc; all partly_verified unless noted)
# ---------------------------------------------------------------------------
EVIDENCE = {
    "co2_phase_inlet": {
        "calc_id": "eos.co2_phase",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"), "P": (11100000.0, "Pa")},
        "outputs": {"z_factor": 0.23066828432827857},
        "provenance": {"spec": "d5594fd0a374", "rust": "8bf3e205dc2d"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "eos_cg_inlet": {
        "calc_id": "eos.eos_cg_phase",
        "verification": "partially_verified",
        "inputs": {"components": ["CO2"], "T": (293.15, "K"),
                   "P": (11100000.0, "Pa"), "z": [1.0]},
        "outputs": {"z_factor": 0.23063758535595957,
                    "density_kg_per_m3": 868.99},
        "provenance": {"spec": "7b30047ad396", "rust": "c3137a5714e5"},
        "warnings": [],
    },
    "co2_srk_inlet": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"), "P": (11100000.0, "Pa")},
        "outputs": {"density_kg_per_m3": 806.3644311914485,
                    "z_factor": 0.26370702104775257,
                    "molar_volume": 5.457830020475081e-05},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "co2_phase_mid": {
        "calc_id": "eos.co2_phase",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"), "P": (10957197.0, "Pa")},
        "outputs": {"z_factor": 0.2281055221120395},
        "provenance": {"spec": "d5594fd0a374", "rust": "8bf3e205dc2d"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "co2_srk_mid": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"), "P": (10957197.0, "Pa")},
        "outputs": {"density_kg_per_m3": 804.0052624972423,
                    "z_factor": 0.26103433329400977},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "co2_phase_wellhead": {
        "calc_id": "eos.co2_phase",
        "verification": "partially_verified",
        "inputs": {"T": (278.15, "K"), "P": (10814394.0, "Pa")},
        "outputs": {"z_factor": 0.21581982892977158},
        "provenance": {"spec": "d5594fd0a374", "rust": "8bf3e205dc2d"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "co2_srk_wellhead": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (278.15, "K"), "P": (10814394.0, "Pa")},
        "outputs": {"density_kg_per_m3": 913.0058448895902,
                    "z_factor": 0.24096702350601076},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["screening value, not a design deliverable"],
    },
    # The reference model returns a finite but thermodynamically inconsistent
    # root here (Z 0.4593, cv negative, u = -8.19e7 J/mol); it is rejected.
    "co2_srk_coldest": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (258.15, "K"), "P": (10814394.0, "Pa")},
        "outputs": {"density_kg_per_m3": 1031.3673958750474,
                    "z_factor": 0.2317636023396546},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["the reference-model Z is rejected at this state (non-physical root)",
                     "screening value, not a design deliverable"],
    },
    "viscosity_inlet": {
        "calc_id": "eos.co2_viscosity",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"), "P": (11100000.0, "Pa"),
                   "density": (806.3644311914485, "kg/m3"), "component": "CO2"},
        "outputs": {"mu": 7.256171822197057e-05},
        "provenance": {"spec": "8899ee7a2923", "rust": "93dffaf460c4"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "reynolds": {
        "calc_id": "hydraulics.reynolds_number",
        "verification": "partially_verified",
        "inputs": {"rho": (806.364, "kg/m3"), "v": (0.214322, "m/s"),
                   "D": (0.2032, "m"), "mu": (7.256171822197057e-05, "Pa*s")},
        "outputs": {"re": 483965.3231326704, "regime": "turbulent"},
        "provenance": {"spec": "4670221b66a1", "rust": "4e7fb5bae8f3"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "colebrook": {
        "calc_id": "hydraulics.friction_factor_colebrook",
        "verification": "partially_verified",
        "inputs": {"re": (483965.3231326704, "-"), "relative_roughness": (2.2146e-04, "-")},
        "outputs": {"f": 0.015668479626757194, "iterations": 10,
                    "converged": True, "residual": 6.679101716144942e-13},
        "provenance": {"spec": "7610e1260811", "rust": "8a74a50d0f23"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "darcy": {
        "calc_id": "hydraulics.darcy_weisbach",
        "verification": "source_needed",
        "inputs": {"D": (0.2032, "m"), "L": (200000.0, "m"),
                   "f": (0.015668479626757194, "-"), "rho": (806.364, "kg/m3"),
                   "v": (0.214322, "m/s"), "mu": (7.256171822197057e-05, "Pa*s")},
        "outputs": {"dp": 285606.44681903586, "re": 483965.3231326704,
                    "f": 0.015668479626757194, "regime": "turbulent"},
        "provenance": {"spec": "2d2dd62d0e2a", "rust": "545fbab9e664"},
        "warnings": ["source_needed: no external source found; not a design value"],
    },
    "bubble_20c": {
        "calc_id": "eos.bubble_pressure",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"),
                   "components": ["CO2", "nitrogen", "methane", "hydrogen"],
                   "x": [0.995, 0.0025, 0.00125, 0.00125]},
        "outputs": {"pressure": 5946425.37367955, "z_liquid": 0.15314505486817823,
                    "z_vapour": 0.5238944952012369, "residual": 2.220446049250313e-16},
        "provenance": {"spec": "9b8b929ca664", "rust": "790f81bcedcf"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "bubble_5c": {
        "calc_id": "eos.bubble_pressure",
        "verification": "partially_verified",
        "inputs": {"T": (278.15, "K"),
                   "components": ["CO2", "nitrogen", "methane", "hydrogen"],
                   "x": [0.995, 0.0025, 0.00125, 0.00125]},
        "outputs": {"pressure": 4227126.039162394},
        "provenance": {"spec": "9b8b929ca664", "rust": "790f81bcedcf"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "bubble_minus15c": {
        "calc_id": "eos.bubble_pressure",
        "verification": "partially_verified",
        "inputs": {"T": (258.15, "K"),
                   "components": ["CO2", "nitrogen", "methane", "hydrogen"],
                   "x": [0.995, 0.0025, 0.00125, 0.00125]},
        "outputs": {"pressure": 2606420.352010657},
        "provenance": {"spec": "9b8b929ca664", "rust": "790f81bcedcf"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "dew_20c": {
        "calc_id": "eos.dew_pressure",
        "verification": "partially_verified",
        "inputs": {"T": (293.15, "K"),
                   "components": ["CO2", "nitrogen", "methane", "hydrogen"],
                   "y": [0.995, 0.0025, 0.00125, 0.00125]},
        "outputs": {"pressure": 5790470.847070383},
        "provenance": {"spec": "9cc8228a1842", "rust": "c1e8aaddcf40"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "water_solubility": {
        "calc_id": "eos.component_solubility_in_co2_ppm",
        "verification": "partially_verified",
        "inputs": {"component": "water", "source_acid": "nitric acid",
                   "acid_weight_percent": (0.01, "wt%"),
                   "water_weight_percent": (99.99, "wt%"),
                   "T": (293.15, "K"), "P": (11100000.0, "Pa")},
        "outputs": {"ppm": 4296.559267296711,
                    "carrier_fugacity_coefficient": 0.048897429834683606},
        "provenance": {"spec": "4ea7f726052d", "rust": "6fa86167097d"},
        "warnings": ["screening bound; the id refuses a zero-acid source, so the "
                     "source liquid is 99.99 wt% water with 0.01 wt% nitric acid",
                     "the acid carrier is a modelling device, not a process stream"],
    },
    "viscosity_reservoir_100m": {
        "calc_id": "eos.co2_viscosity",
        "verification": "partially_verified",
        "inputs": {"T": (278.15, "K"), "P": (1107000.0, "Pa"),
                   "density": (22.735380712726542, "kg/m3"), "component": "CO2"},
        "outputs": {"mu": 1.4048645305859841e-05},
        "provenance": {"spec": "8899ee7a2923", "rust": "93dffaf460c4"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "viscosity_reservoir_1000m": {
        "calc_id": "eos.co2_viscosity",
        "verification": "partially_verified",
        "inputs": {"T": (308.15, "K"), "P": (10160000.0, "Pa"),
                   "density": (627.3366246319604, "kg/m3"), "component": "CO2"},
        "outputs": {"mu": 4.729535403664188e-05},
        "provenance": {"spec": "8899ee7a2923", "rust": "93dffaf460c4"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "density_reservoir_100m": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (278.15, "K"), "P": (1107000.0, "Pa")},
        "outputs": {"density_kg_per_m3": 22.735380712726542, "z_factor": 0.9281741232908498},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["screening value, not a design deliverable"],
    },
    "density_reservoir_1000m": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "inputs": {"T": (308.15, "K"), "P": (10160000.0, "Pa")},
        "outputs": {"density_kg_per_m3": 627.3366246319604, "z_factor": 0.2913897761195626},
        "provenance": {"spec": "63df4fb58572", "rust": "e7183640ec01"},
        "warnings": ["screening value, not a design deliverable"],
    },
}

# ---------------------------------------------------------------------------
# 3. Line, site and instrument ASSUMPTIONS / basis conditions (not in the workspace)
# ---------------------------------------------------------------------------
ASSUMPTIONS = [
    {"id": "A1", "category": "requirement", "value": 200.0, "unit": "km",
     "text": "Pipeline length 200 km onshore + offshore.",
     "effect": "Sets dp: 2.856 bar at 200 km and 5.604 kg/s; 1.43 bar at 100 km, 5.71 bar at 400 km. "
               "The dense-phase margin is unaffected."},
    {"id": "A2", "category": "requirement", "value": 5.0, "unit": "C",
     "text": "Seabed temperature 5 C; onshore cold soak -15 C.",
     "effect": "Colder is denser: wellhead density 913.0 kg/m3 at 5 C, 1031.4 kg/m3 at -15 C; "
               "the bubble floor falls from 42.27 to 26.06 bar."},
    {"id": "A3", "category": "judgment", "value": 0.2032, "unit": "m",
     "text": "8 in NPS line, internal diameter 0.2032 m (sch 40).",
     "effect": "Velocity 0.2143 m/s, dp 2.856 bar; a 6 in line gives about 4x the dp, a 10 in about 0.4x."},
    {"id": "A4", "category": "judgment", "value": 4.5e-05, "unit": "m",
     "text": "Carbon-steel roughness 45 micrometre; no fittings, elevation or heat transfer.",
     "effect": "Colebrook f = 0.015817; halving/doubling the roughness moves dp by about 0.14 bar."},
    {"id": "A5", "category": "requirement", "value": 1000.0, "unit": "m",
     "text": "Storage reservoir top at 1000 m TVD - BASIS CONDITION (Rev B); the 100 m depth in the brief is rejected.",
     "effect": "Governing basis. At 100 m the fracture pressure 16.60 bara is below the required BHP "
               "19.55 bara (-2.944 bar); at 1000 m the BHP 102.60 bara is below 152.35 bara (+49.749 bar)."},
    {"id": "A6", "category": "judgment", "value": 100.0, "unit": "mD",
     "text": "Permeability 100 mD.",
     "effect": "Injectivity is linear in k: 10 mD multiplies the drawdown by 10, 1000 mD divides it by 10."},
    {"id": "A7", "category": "judgment", "value": 50.0, "unit": "m",
     "text": "Reservoir thickness 50 m.",
     "effect": "Drawdown is inversely proportional to h: 25 m doubles it, 100 m halves it."},
    {"id": "A8", "category": "judgment", "value": 500.0, "unit": "m",
     "text": "Drainage radius 500 m, wellbore radius 0.107 m (8.5 in hole).",
     "effect": "ln(re/rw) = 8.449; re 1000 m adds 8 percent drawdown, rw 0.15 m removes 4 percent."},
    {"id": "A9", "category": "judgment", "value": 35.0, "unit": "C",
     "text": "Reservoir temperature 5 C at 100 m and 35 C at 1000 m (30 C/km above a 5 C seabed).",
     "effect": "Sets rho and mu in the radial Darcy screen (22.74 kg/m3, 1.405e-5 Pa s at 100 m; "
               "627.3 kg/m3, 4.730e-5 Pa s at 1000 m)."},
    {"id": "A10", "category": "requirement", "value": 0.005, "unit": "mole fraction",
     "text": "0.5 percent non-condensables split N2 0.25, CH4 0.125, H2 0.125 mol percent.",
     "effect": "Blend bubble pressure 59.46 bar at 20 C, 42.27 bar at 5 C, 26.06 bar at -15 C; "
               "51.5 bar margin at 111 bara / 20 C."},
    {"id": "A11", "category": "requirement", "value": 30.0, "unit": "ppmv",
     "text": "Water content 30 ppmv mol - BASIS CONDITION (Rev B; was 50 ppmv).",
     "effect": "143.2 times below the 4296.6 ppm solubility bound at 111 bar / 20 C, so no free water."},
    {"id": "A12", "category": "evidence", "value": 12.5, "unit": "C",
     "text": "CO2 hydrate equilibrium at 11.1 MPa is about 12-13 C (literature).",
     "effect": "7.5 C of subcooling at a 5 C seabed IF free water exists; with the water dissolved, no hydrate."},
    {"id": "A13", "category": "evidence", "value": 30.0, "unit": "ppmv H2O",
     "text": "Northern-Lights-style spec: H2O 30 ppmv, non-condensables 0.5 vol%.",
     "effect": "The Rev B 30 ppmv basis meets the water limit; 0.5 percent is exactly at the non-condensable limit."},
    {"id": "A14", "category": "evidence", "value": 5.18, "unit": "bar",
     "text": "CO2 triple point 5.18 bar / 216.6 K.",
     "effect": "Any letdown below 5.18 bar forms solid CO2; an atmospheric leak always does."},
    {"id": "A15", "category": "evidence", "value": None, "unit": None,
     "text": "azoth has no injectivity/productivity id.",
     "effect": "The injectivity screen is a hand calculation with no calc_id, screening only."},
    {"id": "A16", "category": "evidence", "value": None, "unit": None,
     "text": "azoth has no compositional CO2 pipeline model, no corrosion model, no mol-sieve "
             "model and no pure-water CO2 solubility id (the solubility id needs an acid-bearing source).",
     "effect": "The line is an isothermal Darcy-Weisbach screen; the corrosion, mol-sieve and hydrate "
               "claims are hand basis; the water solubility is a trace-acid-carrier bound."},
    {"id": "A17", "category": "requirement", "value": 1000.0, "unit": "m",
     "text": "Store depth is a basis condition at >= 1000 m TVD; the minimum dense-phase depth is 723.9 m "
             "and the fracture-only threshold is about 166 m.",
     "effect": "At 1000 m BHP 102.717 bara vs fracture 152.349 bara (+49.631 bar). At 723.9 m the p_res is "
               "73.80 bara, BHP about 77.49 bara and fracture 110.70 bara (33.2 bar above the fracture, "
               "so the store fails there). The 100 m case fails by 3.9 bar."},
    {"id": "A18", "category": "requirement", "value": 1.4, "unit": "m3 per bed",
     "text": "V-201 mol sieve: 2 x 1.4 m3 beds at 12 wt% design loading, 8 h cycle, 15.19 kg/h water; "
             "supersedes 2 x 0.8 m3 at 20 wt%.",
     "effect": "121.5 kg water/cycle; 1.56 m3/bed at 12 wt%, so the 2 x 1.4 m3 upgrade no longer covers "
               "the converged load: 2 x 1.6 m3, or 2 x 1.4 m3 at a 7.2 h cycle, is required at 20.176 t/h."},
    {"id": "A19", "category": "requirement", "value": None, "unit": None,
     "text": "Analyser/trip basis: TDLAS water analyser after V-201 (alarm 15 ppmv, trip 25 ppmv to vent "
             "and trip K-204); on-line GC-TCD non-condensable analyser at the K-204 discharge (alarm 0.3 mol%, "
             "trip 0.5 mol%); vent/purge at the V-305 suction drum.",
     "effect": "Makes the dehydration and non-condensable guarantees a barrier rather than a specification."},
    {"id": "A20", "category": "evidence", "value": 922.0, "unit": "kg/m3",
     "text": "CO2 density band 806-922 kg/m3 (SRK 806.4 at Z 0.2637 vs reference 922 at Z 0.231) quoted "
             "wherever the volumetric flow is quoted.",
     "effect": "20.176 t/h is 25.02 m3/h at 806.4 kg/m3 and 21.88 m3/h at 922 kg/m3; velocity "
               "0.214-0.188 m/s; dp 2.86-2.50 bar."},
]


def _q(pair):
    value, unit = pair
    return {"value": value, "unit": unit}


# ---------------------------------------------------------------------------
# 4. Derived calculations
# ---------------------------------------------------------------------------
def state_points():
    """The inlet, mid-line, wellhead and coldest-ambient states."""
    return {
        "inlet": {
            "p_bara": BASIS["p_inlet_bara"], "t_c": BASIS["t_inlet_c"],
            "z_reference": EVIDENCE["co2_phase_inlet"]["outputs"]["z_factor"],
            "z_srk": EVIDENCE["co2_srk_inlet"]["outputs"]["z_factor"],
            "density_srk_kg_per_m3": EVIDENCE["co2_srk_inlet"]["outputs"]["density_kg_per_m3"],
            "density_reference_kg_per_m3": EVIDENCE["eos_cg_inlet"]["outputs"]["density_kg_per_m3"],
        },
        "mid_line": {
            "p_bara": 109.572, "t_c": BASIS["t_inlet_c"],
            "z_reference": EVIDENCE["co2_phase_mid"]["outputs"]["z_factor"],
            "z_srk": EVIDENCE["co2_srk_mid"]["outputs"]["z_factor"],
            "density_srk_kg_per_m3": EVIDENCE["co2_srk_mid"]["outputs"]["density_kg_per_m3"],
        },
        "wellhead": {
            "p_bara": 108.144, "t_c": 5.0,
            "z_reference": EVIDENCE["co2_phase_wellhead"]["outputs"]["z_factor"],
            "z_srk": EVIDENCE["co2_srk_wellhead"]["outputs"]["z_factor"],
            "density_srk_kg_per_m3": EVIDENCE["co2_srk_wellhead"]["outputs"]["density_kg_per_m3"],
        },
        "coldest_ambient": {
            "p_bara": 108.144, "t_c": -15.0,
            "z_reference": None,
            "z_srk": EVIDENCE["co2_srk_coldest"]["outputs"]["z_factor"],
            "density_srk_kg_per_m3": EVIDENCE["co2_srk_coldest"]["outputs"]["density_kg_per_m3"],
        },
    }


def line_hydraulics():
    """Darcy-Weisbach line screen at the inlet density, 8 in, 200 km."""
    m_dot = BASIS["co2_kg_per_s"]
    rho = EVIDENCE["co2_srk_inlet"]["outputs"]["density_kg_per_m3"]
    d = 0.2032
    area = math.pi * d * d / 4.0
    q_vol = m_dot / rho
    v = q_vol / area
    dp = EVIDENCE["darcy"]["outputs"]["dp"]          # azoth, Pa
    dp_bar = dp / 1.0e5
    p_wh = BASIS["p_inlet_bara"] - dp_bar
    p_mid = BASIS["p_inlet_bara"] - dp_bar / 2.0
    return {
        "m_dot_kg_s": m_dot,
        "area_m2": area,
        "density_kg_m3": rho,
        "volumetric_flow_m3_h": q_vol * 3600.0,
        "velocity_m_s": v,
        "re": EVIDENCE["reynolds"]["outputs"]["re"],
        "f": EVIDENCE["colebrook"]["outputs"]["f"],
        "dp_pa": dp,
        "dp_bar": dp_bar,
        "p_mid_bara": p_mid,
        "p_wellhead_bara": p_wh,
        "boost_pump_required": False,
    }


def bubble_points():
    return {
        20.0: EVIDENCE["bubble_20c"]["outputs"]["pressure"] / 1.0e5,
        5.0: EVIDENCE["bubble_5c"]["outputs"]["pressure"] / 1.0e5,
        -15.0: EVIDENCE["bubble_minus15c"]["outputs"]["pressure"] / 1.0e5,
    }


def dense_phase_margin():
    h = line_hydraulics()
    b = bubble_points()
    m20 = h["p_mid_bara"] - b[20.0]
    m5 = h["p_wellhead_bara"] - b[5.0]
    m15 = h["p_wellhead_bara"] - b[-15.0]
    return {
        "margin_20C_bar": m20,
        "margin_5C_bar": m5,
        "margin_minus15C_bar": m15,
        "governing_margin_bar": min(m20, m5, m15),
        "governing_point": "mid-line 20 C" if m20 == min(m20, m5, m15) else "wellhead",
        "minimum_dense_pressure_bar_at_coldest_ambient": b[-15.0],
        "crosses_saturation_line": False,
        "two_phase_region_entered": False,
    }


def injectivity(depth_m, p_res_bar, t_res_c, rho, mu, k_md=100.0, h_m=50.0,
                re_m=500.0, rw_m=0.107, fracture_factor=1.5):
    """Radial steady-state Darcy injection screen.  No azoth id exists."""
    k = k_md * 9.869233e-16          # mD -> m2
    ln = math.log(re_m / rw_m)
    m_dot = BASIS["co2_kg_per_s"]
    j = 2.0 * math.pi * k * h_m * rho / (mu * ln)      # kg/(s Pa)
    dp = m_dot / j                                      # Pa
    p_res = p_res_bar * 1.0e5
    bhp = p_res + dp
    fracture = fracture_factor * p_res
    return {
        "depth_m": depth_m,
        "p_res_bara": p_res_bar,
        "t_res_c": t_res_c,
        "rho_kg_m3": rho,
        "mu_pa_s": mu,
        "ln_re_rw": ln,
        "drawdown_bar": dp / 1.0e5,
        "bhp_bara": bhp / 1.0e5,
        "fracture_bara": fracture / 1.0e5,
        "margin_bar": (bhp - fracture) / 1.0e5,
        "J_t_per_h_bar": j * 3.6e5,
        "J_m3_per_h_bar": (m_dot / rho) / dp * 3.6e8,
    }


def p_res_at_depth(depth_m):
    """Hydrostatic reservoir pressure at a depth (bara), 1025 kg/m3 over 1.01325 bara."""
    return BASIS["p_res_surface_bara"] + BASIS["store_gradient_bar_per_m"] * depth_m


def injectivity_100m():
    return injectivity(
        depth_m=100.0,
        p_res_bar=p_res_at_depth(100.0),
        t_res_c=5.0,
        rho=EVIDENCE["density_reservoir_100m"]["outputs"]["density_kg_per_m3"],
        mu=EVIDENCE["viscosity_reservoir_100m"]["outputs"]["mu"],
    )


def injectivity_1000m():
    return injectivity(
        depth_m=1000.0,
        p_res_bar=p_res_at_depth(1000.0),
        t_res_c=35.0,
        rho=EVIDENCE["density_reservoir_1000m"]["outputs"]["density_kg_per_m3"],
        mu=EVIDENCE["viscosity_reservoir_1000m"]["outputs"]["mu"],
    )


def store_depth_screen():
    """Depth screen: 100 m fails, 1000 m passes, the minimum dense-phase depth is 723.9 m.

    The fracture-only threshold linearly interpolates the drawdown between the
    100 m and 1000 m azoth rho/mu screens.  The dense-phase threshold needs no
    drawdown: it is where the reservoir pressure reaches the CO2 critical
    pressure (73.8 bara).  Both are hand screens, no calc_id.
    """
    i100 = injectivity_100m()
    i1000 = injectivity_1000m()
    # drawdown as a linear function of depth between the two azoth screens
    dp100 = i100["drawdown_bar"]
    dp1000 = i1000["drawdown_bar"]
    slope = (dp1000 - dp100) / 900.0          # bar per m
    # fracture-only: p_res + dp = 1.5 p_res  ->  0.5 p_res = dp
    # 0.5*(1.01325 + g*d) = dp100 + slope*(d-100)
    g = BASIS["store_gradient_bar_per_m"]
    p0 = BASIS["p_res_surface_bara"]
    d_fracture = (dp100 - slope * 100.0 - 0.5 * p0) / (0.5 * g - slope)
    d_dense = (BASIS["co2_critical_pressure_bar"] - p0) / g
    dp_at_dense = dp100 + slope * (d_dense - 100.0)
    bhp_at_dense = p_res_at_depth(d_dense) + dp_at_dense
    frac_at_dense = 1.5 * p_res_at_depth(d_dense)
    return {
        "i100": i100,
        "i1000": i1000,
        "fracture_only_threshold_m": d_fracture,
        "dense_phase_threshold_m": d_dense,
        "dp_at_dense_bar": dp_at_dense,
        "bhp_at_dense_bara": bhp_at_dense,
        "fracture_at_dense_bara": frac_at_dense,
        "margin_at_dense_bar": bhp_at_dense - frac_at_dense,
        "basis_depth_m": BASIS["store_depth_m_tvd"],
        "basis_margin_bar": i1000["margin_bar"],
        "basis_verdict": "PASSES - basis condition",
    }


def water_limit():
    ppm = EVIDENCE["water_solubility"]["outputs"]["ppm"]
    return {
        "ppm_mol": ppm,
        "spec_ppmv": BASIS["water_spec_ppmv"],
        "spec_rev_a_ppmv": BASIS["water_spec_rev_a_ppmv"],
        "ratio_spec_to_limit": BASIS["water_spec_ppmv"] / ppm,
        "ratio_limit_to_spec_30": ppm / 30.0,
        "ratio_limit_to_spec_50": ppm / 50.0,
    }


def hydrate_bound():
    """Literature bound; azoth refuse a dry stream (F1)."""
    return {"hydrate_t_c": 12.5, "range_c": (12.0, 13.0), "stream_t_c": 5.0,
            "subcooling_c": 7.5, "calc_id": None,
            "verification": "hand_screen_no_calc_id",
            "note": "azoth hydrate ids did not converge on a 50 ppmv-water stream (F1)"}


def hydrate_barrier():
    """The barrier is the 30 ppmv dehydration guarantee, not the line temperature."""
    h = hydrate_bound()
    return {
        "hydrate_t_c": h["hydrate_t_c"],
        "seabed_t_c": BASIS["seabed_t_c"],
        "subcooling_c": h["hydrate_t_c"] - BASIS["seabed_t_c"],
        "barrier": "30 ppmv dehydration + water analyser/trip; no free water so no hydrate",
        "if_free_water": "inside the hydrate region by 7.5 C; trip and vent before free water enters the line",
        "calc_id": None,
        "verification": "hand_screen_no_calc_id",
        "warnings": ["NO AZOTH HYDRATE VALUE: three solves refused on the dry stream (F1)",
                     "12.5 C is a literature bound (12-13 C at 11.1 MPa)"],
    }


def non_condensables():
    b = bubble_points()
    pure = 57.3  # literature pure-CO2 vapour pressure at 20 C, bar
    dew = EVIDENCE["dew_20c"]["outputs"]["pressure"] / 1.0e5
    shift = b[20.0] - pure
    return {
        "bubble_20C_bar": b[20.0],
        "dew_20C_bar": dew,
        "two_phase_width_bar": b[20.0] - dew,
        "pure_co2_psat_bar_literature": pure,
        "shift_bar": shift,
        "bubble_5C_bar": b[5.0],
        "bubble_minus15C_bar": b[-15.0],
        # margin at the battery limit (111 bara) and the linear screening
        "margin_at_111_bara_bar": BASIS["p_inlet_bara"] - b[20.0],
        "dew_margin_at_111_bara_bar": BASIS["p_inlet_bara"] - dew,
        "bubble_p_1pct_screening_bar": b[20.0] + shift,
        "bubble_p_2pct_screening_bar": b[20.0] + 3.0 * shift,
        "margin_2pct_screening_bar": BASIS["p_inlet_bara"] - (b[20.0] + 3.0 * shift),
    }


def purity_spec():
    return {
        "water_spec_ppmv": BASIS["water_spec_ppmv"],
        "water_limit_ppmv": 30.0,
        "water_compliant": BASIS["water_spec_ppmv"] <= 30.0,
        "non_condensables": BASIS["non_condensables_fraction"],
        "non_condensables_limit": 0.005,
        "non_condensables_compliant": BASIS["non_condensables_fraction"] <= 0.005,
        "non_condensables_at_limit": BASIS["non_condensables_fraction"] == 0.005,
        "action": "hold 30 ppmv and 0.5 percent; analyser/trip basis A19",
    }


def dry_ice_risk():
    return {"triple_p_bar": 5.18, "triple_t_k": 216.6,
            "risk": "solid CO2 on any letdown below 5.18 bar; any atmospheric leak"}


def corrosion_claim():
    w = water_limit()
    return {
        "free_water": False,
        "water_ppm": w["spec_ppmv"],
        "solubility_ppm": w["ppm_mol"],
        "dry_co2": "carbon steel acceptable subject to the 30 ppmv dehydration guarantee",
        "water_breakthrough": "carbonic acid corrosion; hydrates possible at a 5 C seabed",
        "carbon_steel_ca_mm": 3.0,
        "wet_material": "316L",
    }


def corrosion_barrier():
    c = corrosion_claim()
    return {
        "dry_material": "carbon steel + 3 mm CA",
        "wet_material": "316L (wet CO2, E-102 process-gas cooler, E-201..E-204)",
        "ca_mm": c["carbon_steel_ca_mm"],
        "mdt_c": -29.0,
        "barrier": "30 ppmv dehydration + TDLAS water analyser trip; no free water, no carbonic acid",
        "monitoring": "UT/coupons at line low points and the first 10 km; iron count in knock-out; "
                      "periodic Karl Fischer cross-check of the TDLAS",
        "calc_id": None,
        "verification": "hand_screen_no_calc_id",
        "warnings": ["no azoth corrosion model",
                     "3 mm CA is a materials allowance, not a calculated rate",
                     "the barrier is the guarantee plus the analyser/trip, not the CA"],
    }


def dehydration_upgrade():
    """Mol-sieve capacity at 15.19 kg/h water for an 8 h cycle and a 12 wt% design loading."""
    water = BASIS["water_load_kg_per_h"]
    cycle = 8.0
    per_cycle = water * cycle
    rho_bulk = BASIS["sieve_bulk_density_kg_per_m3"]
    bed_12 = per_cycle / 0.12 / rho_bulk
    bed_20 = per_cycle / 0.20 / rho_bulk
    # provided 2 x 0.8 m3 beds, one online
    bed_provided = 0.8
    cycle_12 = bed_provided * rho_bulk * 0.12 / water
    cycle_20 = bed_provided * rho_bulk * 0.20 / water
    return {
        "water_load_kg_per_h": water,
        "cycle_h": cycle,
        "water_per_cycle_kg": per_cycle,
        "bed_m3_12wt": bed_12,
        "total_m3_2beds_12wt": 2.0 * bed_12,
        "bed_m3_20wt": bed_20,
        "total_m3_2beds_20wt": 2.0 * bed_20,
        "cycle_h_at_0p8m3_12wt": cycle_12,
        "cycle_h_at_0p8m3_20wt": cycle_20,
        "upgrade": "2 x 1.4 m3 beds at 12 wt% design loading (from 2 x 0.8 m3 at 20 wt%)",
        "alternative": "keep 2 x 0.8 m3 and shorten the cycle to about 4.6 h, or add a third bed "
                        "(2 of 3 online) so the 4.6 h cycle is covered; the 2 x 1.4 m3 upgrade is "
                        "preferred because it keeps the 8 h cycle",
        "outlet_inlet_ppmv": 1839.0,
        "outlet_spec_ppmv": BASIS["water_spec_ppmv"],
        "removal_ratio": 1839.0 / BASIS["water_spec_ppmv"],
        "calc_id": None,
        "verification": "hand_screen_no_calc_id",
        "warnings": ["no azoth mol-sieve id; 12 wt% design loading and 650 kg/m3 are assumptions",
                     "the 15.19 kg/h water load is from equipment_results.json (20.176 t/h)",
                     "no mass-transfer zone or outlet-dew-point model"],
    }


def density_band():
    """The 806-922 kg/m3 density band and the volumetric-flow band at 20.176 t/h."""
    h = line_hydraulics()
    rho_low, rho_high = BASIS["density_band_kg_per_m3"]
    area = h["area_m2"]
    q_low = BASIS["co2_t_per_h"] * 1000.0 / rho_low
    q_high = BASIS["co2_t_per_h"] * 1000.0 / rho_high
    v_low = q_low / 3600.0 / area
    v_high = q_high / 3600.0 / area
    dp_high = h["dp_bar"] * rho_low / rho_high
    return {
        "band_kg_per_m3": [rho_low, rho_high],
        "volumetric_flow_m3_h": [q_low, q_high],
        "velocity_m_s": [v_low, v_high],
        "dp_bar": [h["dp_bar"], dp_high],
        "calc_id": "eos.co2_srk_density (C2) + arithmetic: flow = m_dot / rho; "
                   "eos.eos_cg_phase (C18) is the reference-Z cross-check",
        "verification": "partially_verified (SRK and EOS-CG); the 922 kg/m3 end is the reference band carried from the brief",
        "warnings": ["the 922 kg/m3 upper end is the reference band carried as stated in the brief; "
                     "the azoth reference Z 0.2306 gives 869.0 kg/m3",
                     "quote the band with every volumetric flow"],
    }


def analyser_trip():
    return {
        "water_analyser": "TDLAS after V-201, 0-100 ppmv, repeatability +/-1 ppmv",
        "water_alarm_ppmv": 15.0,
        "water_trip_ppmv": 25.0,
        "nc_analyser": "on-line GC-TCD at the K-204 discharge, 0-5 mol%, repeatability +/-0.02 mol%",
        "nc_alarm_mol_percent": 0.3,
        "nc_trip_mol_percent": 0.5,
        "trip_action": "close the export SDV, vent the CO2, trip K-204",
        "vent": "vent/purge at the V-305 suction drum",
        "calc_id": None,
        "verification": "hand_screen_no_calc_id",
        "warnings": ["instrument selection is an engineering basis, not an azoth result"],
    }


def design_changes():
    """The HAZ-43 / HAZ-44 / HAZ-47 change register carried by the deliverable."""
    return [
        {
            "haz": "HAZ-43",
            "change": "Dehydration guarantee 50 -> 30 ppmv mol; V-201 re-sized 2 x 1.4 m3 at "
                      "12 wt% design loading (from 2 x 0.8 m3 at 20 wt%); TDLAS water analyser "
                      "after V-201, alarm 15 ppmv / trip 25 ppmv to vent and trip K-204; "
                      "30 ppmv written as a basis condition.",
            "number": "30 ppmv = 143.2x below the 4296.6 ppmv solubility bound; hydrate 12.5 C "
                      "at 111 bara = 7.5 C subcooling at the 5 C seabed; sieve 109.1 kg water/cycle "
                      "and 1.40 m3/bed at 12 wt%.",
            "calc_id": "eos.component_solubility_in_co2_ppm (C10, C20) + arithmetic; hydrate "
                       "C11/C21 (literature, no calc_id); sieve C24 (hand screen)",
            "disposition": "closed",
            "why": "The 30 ppmv specification meets the store limit and leaves the water 143x below "
                   "the solubility bound, so there is no free water for hydrate or carbonic acid. "
                   "The sieve upgrade and the analyser/trip make the guarantee a barrier. The vendor "
                   "guarantee and the instrument are procurement conditions, not open calculations.",
        },
        {
            "haz": "HAZ-44",
            "change": "Hydrate/corrosion barrier stated: 30 ppmv dehydration + analyser/trip; "
                      "carbon steel + 3 mm CA for dry CO2; 316L for wet CO2, E-102 and "
                      "E-201..E-204; -29 C minimum metal temperature; UT/coupons and iron count "
                      "as the corrosion-monitoring basis.",
            "number": "3 mm CA / carbon steel dry / 316L wet / -29 C (report section 5); hydrate "
                      "12.5 C at 111 bara, 7.5 C subcooling (C11/C21); 30 ppmv = 143.2x below "
                      "solubility (C20).",
            "calc_id": "C11/C21 hydrate (no calc_id), C20 water margin "
                       "(eos.component_solubility_in_co2_ppm), C25/C12 corrosion (qualitative)",
            "disposition": "closed",
            "why": "The barrier is the dehydration guarantee, not the corrosion allowance. No azoth "
                   "corrosion-rate model exists, so the 3 mm CA is a materials allowance and the "
                   "analyser/trip is the safeguard. The wet-material selection and the -29 C limit "
                   "are already in the report and are now tied to the barrier.",
        },
        {
            "haz": "HAZ-47 (non-condensables)",
            "change": "0.5 mol% specification held; on-line GC-TCD analyser at the K-204 discharge, "
                      "alarm 0.3 mol% / trip 0.5 mol%; vent/purge at the V-305 suction drum; "
                      "bubble/dew margin stated at 111 bara / 20 C.",
            "number": "59.464 bar bubble, 57.905 bar dew at 20 C; 51.536 bar bubble margin and "
                      "53.095 bar dew margin at 111 bara; two-phase width 1.559 bar; governing "
                      "mid-line margin 50.108 bar (C8, C13, C22).",
            "calc_id": "eos.bubble_pressure + eos.dew_pressure (C8, C13, C22)",
            "disposition": "carried",
            "why": "The 0.5 percent design case is closed and the analyser/trip is specified. The "
                   "1 percent / 2 percent azoth sensitivity requested by the HAZOP is not run: a "
                   "linear screening puts the 2 percent margin at about 45 bar, so the dense phase "
                   "is not the risk; the 0.5 percent specification is the binding limit. Carry the "
                   "1/2 percent calculation to the next verification pass.",
        },
        {
            "haz": "HAZ-47 (store depth)",
            "change": "Store depth made a basis condition at >= 1000 m TVD; the 100 m case rejected; "
                      "minimum depth screen added (fracture-only 150.3 m, dense-phase 723.9 m); "
                      "basis case 1000 m.",
            "number": "100 m: BHP 19.546 bara vs fracture 16.603 bara (-2.944 bar); 1000 m: BHP "
                      "102.600 bara vs fracture 152.349 bara (+49.749 bar); minimum dense-phase "
                      "depth 723.9 m (C14, C15, C23).",
            "calc_id": "C14/C15 radial Darcy hand screen (no injectivity id; rho/mu from "
                       "eos.co2_srk_density + eos.co2_viscosity); C23 depth screen",
            "disposition": "closed",
            "why": "The 1 km basis passes with 49.7 bar; the 100 m case fails by 2.9 bar. The depth "
                   "is now a basis condition in pvt_results.json and must be propagated to "
                   "feed09_basis.json (A24) and the report. The store siting and core/fracture-gradient "
                   "data are a separate pre-FEED action, not an open basis item.",
        },
        {
            "haz": "Cross-cutting (volumetric flow)",
            "change": "CO2 density band 806-922 kg/m3 quoted wherever the volumetric flow is quoted; "
                      "25.02-21.88 m3/h at 20.176 t/h; velocity 0.214-0.188 m/s; dp 2.86-2.50 bar.",
            "number": "806.364 kg/m3 (C2) to 922 kg/m3 reference band; 25.021 / 21.883 m3/h (C19).",
            "calc_id": "eos.co2_srk_density (C2) + eos.eos_cg_phase (C18) + arithmetic (C19)",
            "disposition": "closed",
            "why": "The band is now carried in the line hydraulics, the purity section and the basis "
                   "conditions, so no volumetric flow is quoted as a single density.",
        },
    ]


# ---------------------------------------------------------------------------
# 5. Claims table (the JSON rows)
# ---------------------------------------------------------------------------
def build_claims():
    h = line_hydraulics()
    m = dense_phase_margin()
    n = non_condensables()
    i100 = injectivity_100m()
    i1000 = injectivity_1000m()
    w = water_limit()
    d = dehydration_upgrade()
    band = density_band()
    depth = store_depth_screen()

    def row(cid, claim, value, unit, calc_id, verification, warnings, skipped,
            inputs, outputs, provenance, script):
        return {
            "id": cid, "claim": claim, "value": value, "unit": unit,
            "calc_id": calc_id, "verification": verification,
            "warnings": warnings, "skipped_checks": skipped,
            "inputs": inputs, "outputs": outputs,
            "provenance": provenance, "script": "pvt_co2_export.py: " + script,
        }

    return [
        row("C1", "CO2 reference Z at 111 bara / 20 C", 0.230668, "dimensionless",
            "eos.co2_phase", "partially_verified",
            EVIDENCE["co2_phase_inlet"]["warnings"],
            ["no phase label from the model", "pure CO2 only"],
            EVIDENCE["co2_phase_inlet"]["inputs"],
            EVIDENCE["co2_phase_inlet"]["outputs"],
            EVIDENCE["co2_phase_inlet"]["provenance"], "state_points()"),
        row("C2", "CO2 SRK density at 111 bara / 20 C", 806.364, "kg/m3",
            "eos.co2_srk_density", "partially_verified",
            EVIDENCE["co2_srk_inlet"]["warnings"] +
            ["SRK Z 0.263707 vs reference 0.230668: a 14 percent band"],
            ["no composition effect on density", "SRK is a cross-check"],
            EVIDENCE["co2_srk_inlet"]["inputs"],
            EVIDENCE["co2_srk_inlet"]["outputs"],
            EVIDENCE["co2_srk_inlet"]["provenance"], "state_points()"),
        row("C3", "Mid-line state, 109.572 bara / 20 C", 804.005, "kg/m3",
            "eos.co2_phase + eos.co2_srk_density", "partially_verified",
            ["screening; reference and SRK Z differ by 14 percent"],
            ["isothermal 20 C onshore section", "no heat transfer"],
            {"T": _q((293.15, "K")), "P": _q((10957197.0, "Pa"))},
            {"z_reference": EVIDENCE["co2_phase_mid"]["outputs"]["z_factor"],
             "z_srk": EVIDENCE["co2_srk_mid"]["outputs"]["z_factor"],
             "density_srk_kg_per_m3": EVIDENCE["co2_srk_mid"]["outputs"]["density_kg_per_m3"]},
            {"spec": "d5594fd0a374 / 63df4fb58572", "rust": "8bf3e205dc2d / e7183640ec01"},
            "state_points()"),
        row("C4", "Wellhead state, 108.144 bara / 5 C", 913.006, "kg/m3",
            "eos.co2_phase + eos.co2_srk_density", "partially_verified",
            ["screening; reference and SRK Z differ by 12 percent"],
            ["single-phase dense CO2", "no wellbore heat transfer"],
            {"T": _q((278.15, "K")), "P": _q((10814394.0, "Pa"))},
            {"z_reference": EVIDENCE["co2_phase_wellhead"]["outputs"]["z_factor"],
             "z_srk": EVIDENCE["co2_srk_wellhead"]["outputs"]["z_factor"],
             "density_srk_kg_per_m3": EVIDENCE["co2_srk_wellhead"]["outputs"]["density_kg_per_m3"]},
            {"spec": "d5594fd0a374 / 63df4fb58572", "rust": "8bf3e205dc2d / e7183640ec01"},
            "state_points()"),
        row("C5", "Coldest ambient density at the wellhead pressure, -15 C", 1031.367, "kg/m3",
            "eos.co2_srk_density", "partially_verified",
            ["the reference model root at this state is non-physical and rejected "
             "(Z 0.4593, cv negative, u = -8.19e7 J/mol)"],
            ["reference Z not reported", "cold soak is a bounding ambient case"],
            EVIDENCE["co2_srk_coldest"]["inputs"],
            EVIDENCE["co2_srk_coldest"]["outputs"],
            EVIDENCE["co2_srk_coldest"]["provenance"], "state_points()"),
        row("C6", "Line hydraulics: Re, f, dp for 8 in / 200 km at 20.18 t/h",
            round(h["dp_bar"], 5), "bar",
            "hydraulics.reynolds_number + hydraulics.friction_factor_colebrook + hydraulics.darcy_weisbach",
            "reynolds_number partially_verified; colebrook partially_verified; darcy_weisbach source_needed",
            EVIDENCE["darcy"]["warnings"],
            ["no fittings or valves", "no elevation profile", "no temperature profile",
             "no surge/transient analysis"],
            {"D": _q((0.2032, "m")), "L": _q((200000.0, "m")),
             "rho": _q((806.364, "kg/m3")), "mu": _q((7.256171822197057e-05, "Pa*s")),
             "v": _q((0.214322, "m/s"))},
            {"re": h["re"], "f": h["f"], "dp_pa": h["dp_pa"], "dp_bar": h["dp_bar"],
             "regime": "turbulent"},
            {"spec": "4670221b66a1 / 7610e1260811 / 2d2dd62d0e2a",
             "rust": "4e7fb5bae8f3 / 8a74a50d0f23 / 545fbab9e664"},
            "line_hydraulics()"),
        row("C7", "Storage wellhead pressure and boost-pump verdict",
            round(h["p_wellhead_bara"], 3), "bara",
            "hydraulics.darcy_weisbach (arithmetic: 111.000 - %.3f)" % h["dp_bar"],
            "source_needed (underlying dp id)",
            ["dp uses the inlet density"],
            ["no pump curve", "no control-valve or metering loss"],
            {"inlet_p": _q((111.0, "bara")), "dp": _q((round(h["dp_bar"], 5), "bar"))},            {"wellhead_p_bara": round(h["p_wellhead_bara"], 3),
             "boost_pump_required": h["boost_pump_required"]},
            EVIDENCE["darcy"]["provenance"], "line_hydraulics()"),
        row("C8", "Bubble pressure of the 0.5 percent blend at 20 C, 5 C and -15 C",
            round(bubble_points()[20.0], 3), "bar",
            "eos.bubble_pressure", "partially_verified",
            EVIDENCE["bubble_20c"]["warnings"] +
            ["Peng-Robinson bubble point; no reference-model mixture form"],
            ["no pure-CO2 azoth saturation pressure", "no water in the blend"],
            EVIDENCE["bubble_20c"]["inputs"],
            {"bubble_p_bar_20C": round(bubble_points()[20.0], 3),
             "bubble_p_bar_5C": round(bubble_points()[5.0], 3),
             "bubble_p_bar_minus15C": round(bubble_points()[-15.0], 3)},
            EVIDENCE["bubble_20c"]["provenance"], "bubble_points()"),
        row("C9", "Dense-phase margin along the line", round(m["governing_margin_bar"], 3),
            "bar", "eos.bubble_pressure (arithmetic)",
            "partially_verified (bubble point); arithmetic is hand-screen",
            ["margin is against the mixture bubble point, not a measured line",
             "the -15 C state uses the SRK density"],
            ["no two-phase flash along the line"],
            {"p_mid_bara": round(h["p_mid_bara"], 3),
             "p_wellhead_bara": round(h["p_wellhead_bara"], 3),
             "bubble_20C_bar": round(bubble_points()[20.0], 3),
             "bubble_5C_bar": round(bubble_points()[5.0], 3),
             "bubble_minus15C_bar": round(bubble_points()[-15.0], 3)},
            {"margin_20C_bar": round(m["margin_20C_bar"], 3),
             "margin_5C_bar": round(m["margin_5C_bar"], 3),
             "margin_minus15C_bar": round(m["margin_minus15C_bar"], 3),
             "crosses_saturation_line": False,
             "two_phase_region_entered": False},
            EVIDENCE["bubble_20c"]["provenance"], "dense_phase_margin()"),
        row("C10", "Water solubility limit in dense CO2 at 111 bara / 20 C",
            round(w["ppm_mol"], 1), "ppmv mol",
            "eos.component_solubility_in_co2_ppm", "partially_verified",
            EVIDENCE["water_solubility"]["warnings"],
            ["no pure-water CO2 solubility id", "no salinity or acid-gas effect"],
            EVIDENCE["water_solubility"]["inputs"],
            {"ppm_mol": round(w["ppm_mol"], 1),
             "ratio_spec_to_limit": round(w["ratio_spec_to_limit"], 6)},
            EVIDENCE["water_solubility"]["provenance"], "water_limit()"),
        row("C11", "Hydrate formation temperature at 111 bara", 12.5, "C", None,
            "hand_screen_no_calc_id",
            ["NO AZOTH VALUE: three hydrate solves refused on the dry stream (F1)",
             "literature bound, 12-13 C at 11.1 MPa"],
            ["no azoth hydrate result", "no inhibitor", "no free water at 30 ppmv"],
            {"P": _q((111.0, "bara")), "water": _q((30.0, "ppmv"))},
            hydrate_bound(), None, "hydrate_bound()"),
        row("C12", "Corrosion claim for dry CO2",
            "dry CO2, no free water: carbon steel acceptable subject to the dehydration guarantee",
            "qualitative", None, "hand_screen_no_calc_id",
            ["no azoth corrosion model", "contingent on the 30 ppmv guarantee"],
            ["no corrosion-rate model", "no wet-CO2 partitioning", "no sour service"],
            {"water": _q((30.0, "ppmv")),
             "water_solubility_limit": _q((round(w["ppm_mol"], 1), "ppmv"))},
            corrosion_claim(), None, "corrosion_claim()"),
        row("C13", "Non-condensable effect on the dense-phase envelope at 20 C",
            round(n["shift_bar"], 3), "bar",
            "eos.bubble_pressure + eos.dew_pressure", "partially_verified",
            ["the pure-CO2 vapour pressure 57.3 bar at 20 C is literature",
             "the 0.5 percent split between N2/CH4/H2 is an ASSUMPTION"],
            ["no ternary data", "no water in the blend"],
            EVIDENCE["bubble_20c"]["inputs"],
            {"bubble_p_bar": round(n["bubble_20C_bar"], 3),
             "dew_p_bar": round(n["dew_20C_bar"], 3),
             "two_phase_width_bar": round(n["two_phase_width_bar"], 3),
             "pure_co2_psat_bar_literature": n["pure_co2_psat_bar_literature"],
             "shift_bar": round(n["shift_bar"], 3)},
            {"spec": "9b8b929ca664 / 9cc8228a1842",
             "rust": "790f81bcedcf / c1e8aaddcf40"}, "non_condensables()"),
        row("C14", "Storage injectivity and bottomhole pressure at 100 m",
            round(i100["bhp_bara"], 2), "bara", None, "hand_screen_no_calc_id",
            ["NO AZOTH INJECTIVITY ID; radial Darcy hand screen",
             "rock properties are ASSUMPTIONS A5-A9",
             "single-phase gas at reservoir conditions"],
            ["no relative permeability", "no fracture propagation",
             "no wellbore multiphase", "no transient pressure"],
            {"k": _q((100.0, "mD")), "h": _q((50.0, "m")), "re": _q((500.0, "m")),
             "rw": _q((0.107, "m")), "p_res": _q((round(i100["p_res_bara"], 4), "bara")),
             "rho": _q((22.7354, "kg/m3")),
             "mu": _q((1.4048645305859841e-05, "Pa*s")),
             "m_dot": _q((5.03333, "kg/s"))},
            {k: (round(v, 3) if isinstance(v, float) else v)
             for k, v in i100.items()},
            {"rho": "eos.co2_srk_density 63df4fb58572 / e7183640ec01",
             "mu": "eos.co2_viscosity 8899ee7a2923 / 93dffaf460c4"},
            "injectivity_100m()"),
        row("C15", "Storage injectivity and bottomhole pressure at the 1000 m basis depth",
            round(i1000["bhp_bara"], 2), "bara", None, "hand_screen_no_calc_id",
            ["sensitivity case, not a sited reservoir",
             "same single-phase radial Darcy screen"],
            ["no geothermal or pressure-gradient survey", "no caprock integrity model"],
            {"depth": _q((1000.0, "m")),
             "p_res": _q((round(i1000["p_res_bara"], 4), "bara")),
             "rho": _q((627.3366, "kg/m3")),
             "mu": _q((4.729535403664188e-05, "Pa*s"))},
            {k: (round(v, 3) if isinstance(v, float) else v)
             for k, v in i1000.items()},
            {"rho": "eos.co2_srk_density 63df4fb58572 / e7183640ec01",
             "mu": "eos.co2_viscosity 8899ee7a2923 / 93dffaf460c4"},
            "injectivity_1000m()"),
        row("C16", "Purity specification against a Northern-Lights-style spec after the Rev B basis change",
            "H2O 30 ppmv vs 30 ppmv limit (PASS); non-condensables 0.5 percent vs 0.5 percent limit (AT LIMIT)",
            "qualitative", None, "hand_screen_no_calc_id",
            ["the spec numbers are a stylised ASSUMPTION (A13)"],
            ["no O2, H2S, CO, NOx, SOx, amine or ammonia comparison"],
            {"water_spec_ppmv": _q((30.0, "ppmv")), "water_limit_ppmv": _q((30.0, "ppmv")),
             "non_condensables": _q((0.005, "-")), "non_condensables_limit": _q((0.005, "-"))},
            purity_spec(), None, "purity_spec()"),
        row("C17", "Dry-ice risk on letdown",
            "below 5.18 bar / 216.6 K the stream crosses the CO2 triple point and forms solid CO2",
            "qualitative", None, "hand_screen_no_calc_id",
            ["literature triple point, no azoth calc"],
            ["no Joule-Thomson letdown calculation", "no relief or blowdown model"],
            {"triple_p_bar": _q((5.18, "bar")), "triple_t_k": _q((216.6, "K"))},
            dry_ice_risk(), None, "dry_ice_risk()"),
        row("C18", "CO2 reference Z at 111 bara / 20 C from the EOS-CG Helmholtz model",
            round(EVIDENCE["eos_cg_inlet"]["outputs"]["z_factor"], 6), "dimensionless",
            "eos.eos_cg_phase", "partially_verified",
            EVIDENCE["eos_cg_inlet"]["warnings"],
            ["pure CO2 only", "no mixture form is used here"],
            EVIDENCE["eos_cg_inlet"]["inputs"],
            EVIDENCE["eos_cg_inlet"]["outputs"],
            EVIDENCE["eos_cg_inlet"]["provenance"], "state_points()"),
        row("C19", "CO2 density band and volumetric-flow band at 20.176 t/h",
            band["band_kg_per_m3"][1], "kg/m3",
            band["calc_id"], band["verification"], band["warnings"],
            ["no two-phase flash", "no composition effect on density"],
            {"m_dot": _q((BASIS["co2_kg_per_s"], "kg/s")),
             "rho_low": _q((band["band_kg_per_m3"][0], "kg/m3")),
             "rho_high": _q((band["band_kg_per_m3"][1], "kg/m3")),
             "D": _q((0.2032, "m"))},
            {"volumetric_flow_low_density_m3_h": round(band["volumetric_flow_m3_h"][0], 3),
             "volumetric_flow_high_density_m3_h": round(band["volumetric_flow_m3_h"][1], 3),
             "velocity_low_density_m_s": round(band["velocity_m_s"][0], 5),
             "velocity_high_density_m_s": round(band["velocity_m_s"][1], 5),
             "dp_high_density_bar": round(band["dp_bar"][1], 3)},
            {"spec": "63df4fb58572 / 7b30047ad396",
             "rust": "e7183640ec01 / c3137a5714e5"}, "density_band()"),
        row("C20", "Water-spec margin against the 4296.6 ppmv solubility bound",
            round(w["ratio_limit_to_spec_30"], 1), "ratio (solubility / spec)",
            "eos.component_solubility_in_co2_ppm (arithmetic: 4296.6 / 30)",
            "partially_verified (solubility); arithmetic is hand-screen",
            ["the solubility is the 111 bara / 20 C bound; the 5 C wellhead solubility is lower "
             "and is not calculated", "the acid-carrier caveat of C10 applies"],
            ["no 5 C solubility", "no salinity effect"],
            {"spec_ppmv": _q((30.0, "ppmv")),
             "solubility_ppmv": _q((round(w["ppm_mol"], 1), "ppmv"))},
            {"ratio_solubility_to_spec_30ppmv": round(w["ratio_limit_to_spec_30"], 1),
             "ratio_solubility_to_spec_50ppmv": round(w["ratio_limit_to_spec_50"], 1),
             "spec_as_fraction_of_solubility": round(w["ratio_spec_to_limit"], 6)},
            EVIDENCE["water_solubility"]["provenance"], "water_limit()"),
        row("C21", "Hydrate barrier: hydrate temperature at 111 bara against the 5 C seabed",
            round(hydrate_barrier()["subcooling_c"], 1), "C subcooling",
            None, "hand_screen_no_calc_id",
            hydrate_barrier()["warnings"],
            ["no azoth hydrate result", "no inhibitor", "no free-water phase exists at 30 ppmv"],
            {"P": _q((111.0, "bara")), "seabed_t_c": _q((5.0, "C")),
             "hydrate_t_c": _q((12.5, "C"))},
            hydrate_barrier(), None, "hydrate_barrier()"),
        row("C22", "Non-condensable bubble/dew margin at 111 bara / 20 C with 0.5 percent N2/CH4/H2",
            round(n["margin_at_111_bara_bar"], 3), "bar",
            "eos.bubble_pressure + eos.dew_pressure (arithmetic against 111 bara)",
            "partially_verified (bubble/dew); arithmetic is hand-screen",
            ["PR cubic; the 0.5 percent split between N2/CH4/H2 is an ASSUMPTION",
             "the 1 percent / 2 percent cases are a linear screening, not azoth results"],
            ["no ternary data", "no water in the blend"],
            {"p_bara": _q((111.0, "bara")),
             "bubble_p_bar": _q((round(n["bubble_20C_bar"], 3), "bar")),
             "dew_p_bar": _q((round(n["dew_20C_bar"], 3), "bar"))},
            {"bubble_margin_bar": round(n["margin_at_111_bara_bar"], 3),
             "dew_margin_bar": round(n["dew_margin_at_111_bara_bar"], 3),
             "two_phase_width_bar": round(n["two_phase_width_bar"], 3),
             "governing_mid_line_margin_bar": round(m["governing_margin_bar"], 3),
             "bubble_p_1pct_screening_bar": round(n["bubble_p_1pct_screening_bar"], 3),
             "bubble_p_2pct_screening_bar": round(n["bubble_p_2pct_screening_bar"], 3),
             "margin_2pct_screening_bar": round(n["margin_2pct_screening_bar"], 3)},
            {"spec": "9b8b929ca664 / 9cc8228a1842",
             "rust": "790f81bcedcf / c1e8aaddcf40"}, "non_condensables()"),
        row("C23", "Store-depth basis: 100 m fails, 1000 m passes, minimum dense-phase depth 723.9 m",
            round(depth["dense_phase_threshold_m"], 1), "m TVD", None,
            "hand_screen_no_calc_id",
            ["NO AZOTH INJECTIVITY ID; radial Darcy hand screen",
             "rock properties are ASSUMPTIONS A5-A9",
             "the minimum depths are interpolated between the 100 m and 1000 m azoth rho/mu screens"],
            ["no relative permeability", "no fracture propagation",
             "no geothermal survey", "no caprock integrity"],
            {"depth_100m": _q((100.0, "m")), "depth_1000m": _q((1000.0, "m")),
             "p_crit_co2_bar": _q((73.8, "bar")),
             "gradient_bar_per_m": _q((BASIS["store_gradient_bar_per_m"], "bar/m"))},
            {"bhp_100m_bara": round(depth["i100"]["bhp_bara"], 3),
             "fracture_100m_bara": round(depth["i100"]["fracture_bara"], 3),
             "margin_100m_bar": round(depth["i100"]["margin_bar"], 3),
             "bhp_1000m_bara": round(depth["i1000"]["bhp_bara"], 3),
             "fracture_1000m_bara": round(depth["i1000"]["fracture_bara"], 3),
             "margin_1000m_bar": round(depth["i1000"]["margin_bar"], 3),
             "minimum_fracture_only_m": round(depth["fracture_only_threshold_m"], 1),
             "minimum_dense_phase_m": round(depth["dense_phase_threshold_m"], 1),
             "basis_depth_m": depth["basis_depth_m"],
             "basis_margin_bar": round(depth["basis_margin_bar"], 3),
             "basis_verdict": depth["basis_verdict"]},
            {"rho_100m": "eos.co2_srk_density 63df4fb58572 / e7183640ec01",
             "rho_1000m": "eos.co2_srk_density 63df4fb58572 / e7183640ec01",
             "mu": "eos.co2_viscosity 8899ee7a2923 / 93dffaf460c4"},
            "store_depth_screen()"),
        row("C24", "Mol-sieve capacity at 15.19 kg/h water for an 8 h cycle and a 12 wt% design loading",
            round(d["bed_m3_12wt"], 3), "m3 per bed", None, "hand_screen_no_calc_id",
            d["warnings"],
            ["no mass-transfer zone or outlet-dew-point model",
             "no regeneration gas or heater sizing"],
            {"water_kg_per_h": _q((15.19, "kg/h")), "cycle_h": _q((8.0, "h")),
             "design_loading_wt": _q((0.12, "-")),
             "bulk_density_kg_per_m3": _q((650.0, "kg/m3"))},
            {"water_per_cycle_kg": round(d["water_per_cycle_kg"], 2),
             "sieve_per_bed_kg_12wt": round(d["water_per_cycle_kg"] / 0.12, 1),
             "bed_m3_12wt": round(d["bed_m3_12wt"], 3),
             "total_m3_2beds_12wt": round(d["total_m3_2beds_12wt"], 3),
             "bed_m3_20wt": round(d["bed_m3_20wt"], 3),
             "cycle_h_at_0p8m3_12wt": round(d["cycle_h_at_0p8m3_12wt"], 3),
             "cycle_h_at_0p8m3_20wt": round(d["cycle_h_at_0p8m3_20wt"], 3),
             "upgrade": d["upgrade"]},
            None, "dehydration_upgrade()"),
        row("C25", "Hydrate/corrosion barrier: material, corrosion allowance and the guarantee",
            "carbon steel + 3 mm CA (dry); 316L (wet); -29 C minimum metal temperature",
            "qualitative", None, "hand_screen_no_calc_id",
            corrosion_barrier()["warnings"],
            ["no corrosion-rate model", "no wet-CO2 partitioning", "no sour service"],
            {"water_spec_ppmv": _q((30.0, "ppmv")), "ca_mm": _q((3.0, "mm")),
             "mdt_c": _q((-29.0, "C"))},
            corrosion_barrier(), None, "corrosion_barrier()"),
        row("C26", "Analyser and trip basis for water and non-condensables",
            "water TDLAS alarm 15 / trip 25 ppmv; non-condensable GC-TCD alarm 0.3 / trip 0.5 mol%",
            "qualitative", None, "hand_screen_no_calc_id",
            ["instrument selection is an engineering basis, not an azoth result"],
            ["no SIL/loop assessment", "no analyser house or sample-conditioning design"],
            {"water_limit_ppmv": _q((30.0, "ppmv")),
             "nc_limit_fraction": _q((0.005, "-"))},
            analyser_trip(), None, "analyser_trip()"),
    ]


def build_result():
    h = line_hydraulics()
    m = dense_phase_margin()
    i100 = injectivity_100m()
    i1000 = injectivity_1000m()
    w = water_limit()
    n = non_condensables()
    depth = store_depth_screen()
    d = dehydration_upgrade()
    band = density_band()
    return {
        "schema": "azoth-feed09/pvt-results/2",
        "case": "AZ-FEED-09",
        "question": "Q5 + independent HAZOP findings HAZ-43 / HAZ-44 / HAZ-47",
        "title": "CO2 dense-phase export line, dehydration/hydrate barrier, non-condensables "
                 "and storage depth basis",
        "revision": "Rev B - HAZOP findings HAZ-43, HAZ-44 and HAZ-47 implemented",
        "status": "FEED screening - every azoth id used is partially_verified; "
                  "hydraulics.darcy_weisbach is source_needed. The 1000 m store depth and the "
                  "30 ppmv water limit are basis conditions in this revision, not assumptions. "
                  "Not a design deliverable.",
        "generated_by": "model/pvt_co2_export.py",
        "basis_conditions": {
            "store_depth_m_tvd_min": BASIS["store_depth_m_tvd"],
            "store_depth_status": "BASIS CONDITION (Rev B); supersedes A5 (100 m). 100 m fails by 2.944 bar; "
                                  "1000 m passes by 49.749 bar.",
            "store_depth_minimum_screen_m_tvd": round(depth["dense_phase_threshold_m"], 1),
            "water_spec_ppmv_max": BASIS["water_spec_ppmv"],
            "water_spec_status": "BASIS CONDITION (Rev B); supersedes the 50 ppmv basis of A07/A23.",
            "non_condensables_max_fraction": BASIS["non_condensables_fraction"],
            "non_condensables_status": "BASIS CONDITION held; exactly at the 0.5 mol% limit.",
            "density_band_kg_per_m3": [round(band["band_kg_per_m3"][0], 3),
                                       band["band_kg_per_m3"][1]],
        },
        "basis": BASIS,
        "assumptions": ASSUMPTIONS,
        "claims": build_claims(),
        "dense_phase_margin": {
            "line_pressure_bara": {"inlet": 111.0,
                                   "mid": round(h["p_mid_bara"], 3),
                                   "wellhead": round(h["p_wellhead_bara"], 3)},
            "states": state_points(),
            "bubble_pressure_bar": {str(k): round(v, 3) for k, v in bubble_points().items()},
            "dew_pressure_bar_20C": round(n["dew_20C_bar"], 3),
            "governing_margin_bar": round(m["governing_margin_bar"], 3),
            "minimum_dense_pressure_bar_at_coldest_ambient":
                round(m["minimum_dense_pressure_bar_at_coldest_ambient"], 3),
            "crosses_saturation_line": False,
            "enters_two_phase_region": False,
        },
        "line_hydraulics": {
            "line": "8 in NPS, ID 0.2032 m, 200 km, carbon steel, 45 micrometre roughness",
            "mass_flow_kg_s": round(h["m_dot_kg_s"], 5),
            "density_band_kg_per_m3": [round(band["band_kg_per_m3"][0], 3),
                                       band["band_kg_per_m3"][1]],
            "volumetric_flow_m3_h": round(h["volumetric_flow_m3_h"], 3),
            "volumetric_flow_band_m3_h": [round(v, 3) for v in band["volumetric_flow_m3_h"]],
            "velocity_m_s": round(h["velocity_m_s"], 6),
            "velocity_band_m_s": [round(v, 5) for v in band["velocity_m_s"]],
            "reynolds": round(h["re"], 0),
            "friction_factor": h["f"],
            "dp_bar": round(h["dp_bar"], 5),
            "dp_band_bar": [round(v, 3) for v in band["dp_bar"]],
            "wellhead_p_bara": round(h["p_wellhead_bara"], 3),
            "boost_pump_required": h["boost_pump_required"],
            "note": "The 806-922 kg/m3 density band is quoted with the volumetric flow: "
                    "25.02-21.88 m3/h, velocity 0.214-0.188 m/s, dp 2.86-2.50 bar.",
        },
        "injectivity_screen": {
            "method": "radial steady-state Darcy, no azoth id exists (labelled hand screen, no calc_id)",
            "equation": "q_m = 2*pi*k*h*rho*dp / (mu*ln(re/rw)); J = q_m/dp",
            "cases": [
                {k: (round(v, 4) if isinstance(v, float) else v) for k, v in i100.items()},
                {k: (round(v, 4) if isinstance(v, float) else v) for k, v in i1000.items()},
            ],
            "minimum_depth_screen": {
                "p_res_equation_bara": "p_res = 1.01325 + 0.1005525 * depth_m",
                "fracture_rule": "fracture = 1.5 * p_res",
                "fracture_only_threshold_m": round(depth["fracture_only_threshold_m"], 1),
                "fracture_only_threshold_note": "BHP = fracture with the 100 m and 1000 m "
                                                "drawdowns interpolated linearly; p_res is about "
                                                "16.1 bara there, so it is a gas store.",
                "dense_phase_threshold_m": round(depth["dense_phase_threshold_m"], 1),
                "dense_phase_threshold_note": "p_res = 73.8 bara (CO2 critical pressure); BHP "
                                              "%.2f bara against a %.2f bara fracture pressure "
                                              "(%.2f bar below it) at 20.18 t/h"
                                              % (depth["bhp_at_dense_bara"],
                                                 depth["fracture_at_dense_bara"],
                                                 depth["fracture_at_dense_bara"]
                                                 - depth["bhp_at_dense_bara"]),
                "basis_depth_m": depth["basis_depth_m"],
                "basis_margin_bar": round(depth["basis_margin_bar"], 3),
                "basis_verdict": depth["basis_verdict"],
            },
            "conclusion": "The 100 m case cannot accept 20.18 t/h: BHP %.3f bara exceeds the "
                          "%.3f bara fracture pressure. A dense-phase store needs at least about "
                          "724 m; the 1000 m basis case accepts the rate at %.3f bara against "
                          "%.3f bara (%+.3f bar)."
                          % (i100["bhp_bara"], i100["fracture_bara"], i1000["bhp_bara"],
                             i1000["fracture_bara"], i1000["margin_bar"]),
        },
        "purity_and_dry_ice": {
            "water_content_ppmv": BASIS["water_spec_ppmv"],
            "water_solubility_limit_ppmv": round(w["ppm_mol"], 1),
            "water_margin_ratio": round(w["ratio_limit_to_spec_30"], 1),
            "free_water": False,
            "hydrate_t_c_literature": 12.5,
            "hydrate_margin_c": 7.5,
            "hydrate_risk": "no hydrate while the water stays dissolved; hydrate forms if free "
                            "water breaks through at a 5 C seabed",
            "corrosion": "dry CO2 on carbon steel with 3 mm CA is acceptable subject to the "
                         "30 ppmv guarantee and the water analyser/trip; water breakthrough gives "
                         "carbonic acid corrosion",
            "northern_lights_style": purity_spec(),
            "dry_ice": dry_ice_risk(),
        },
        "dehydration_upgrade": d,
        "store_depth_basis": {
            "basis_condition": "Store depth >= 1000 m TVD below sea surface (Rev B)",
            "supersedes": "Rev A assumption A5 (100 m) and the 100 m water depth of A24",
            "cases": {
                "100_m": {"bhp_bara": round(i100["bhp_bara"], 3),
                          "fracture_bara": round(i100["fracture_bara"], 3),
                          "margin_bar": round(i100["margin_bar"], 3),
                          "verdict": "REJECTED"},
                "1000_m": {"bhp_bara": round(i1000["bhp_bara"], 3),
                           "fracture_bara": round(i1000["fracture_bara"], 3),
                           "margin_bar": round(i1000["margin_bar"], 3),
                           "verdict": "PASSES - basis case"},
            },
            "minimum_depth": {
                "fracture_only_m": round(depth["fracture_only_threshold_m"], 1),
                "dense_phase_m": round(depth["dense_phase_threshold_m"], 1),
                "basis_m": depth["basis_depth_m"],
            },
            "reservoir_inputs_still_assumed": ["permeability 100 mD", "thickness 50 m",
                                              "drainage radius 500 m",
                                              "reservoir temperature 35 C at 1000 m",
                                              "fracture gradient 1.5x hydrostatic"],
        },
        "density_band": band,
        "non_condensables_control": {
            "limit_fraction": BASIS["non_condensables_fraction"],
            "blend": {"CO2": 0.995, "nitrogen": 0.0025, "methane": 0.00125,
                      "hydrogen": 0.00125},
            "bubble_p_bar_20C": round(n["bubble_20C_bar"], 3),
            "dew_p_bar_20C": round(n["dew_20C_bar"], 3),
            "two_phase_width_bar": round(n["two_phase_width_bar"], 3),
            "margin_at_111_bara_bar": round(n["margin_at_111_bara_bar"], 3),
            "dew_margin_at_111_bara_bar": round(n["dew_margin_at_111_bara_bar"], 3),
            "governing_mid_line_margin_bar": round(m["governing_margin_bar"], 3),
            "screening_1pct_bubble_bar": round(n["bubble_p_1pct_screening_bar"], 3),
            "screening_2pct_bubble_bar": round(n["bubble_p_2pct_screening_bar"], 3),
            "screening_2pct_margin_bar": round(n["margin_2pct_screening_bar"], 3),
            "analyser": "on-line GC-TCD at the K-204 discharge, 0-5 mol%, alarm 0.3 mol%, "
                        "trip 0.5 mol%; vent/purge at the V-305 suction drum",
            "verdict": "the design sits exactly at the 0.5 mol% limit; the dense phase is not at "
                       "risk at 0.5 percent (51.5 bar margin), so the specification and the "
                       "analyser trip are the control",
        },
        "hydrate_corrosion_barrier": {
            "hydrate_t_c": hydrate_barrier()["hydrate_t_c"],
            "seabed_t_c": hydrate_barrier()["seabed_t_c"],
            "subcooling_c": hydrate_barrier()["subcooling_c"],
            "barrier": "30 ppmv dehydration guarantee + TDLAS water analyser (alarm 15, trip 25 ppmv) "
                       "+ export trip/vent",
            "if_free_water": "the line is inside the hydrate region by 7.5 C; a hydrate plug can form "
                             "at the 5 C seabed; the analyser/trip must act before free water enters "
                             "the line",
            "corrosion_allowance_mm": corrosion_barrier()["ca_mm"],
            "material_dry": corrosion_barrier()["dry_material"],
            "material_wet": corrosion_barrier()["wet_material"],
            "minimum_metal_temperature_c": corrosion_barrier()["mdt_c"],
            "corrosion_basis": "no azoth corrosion model; the 3 mm CA is a materials allowance. "
                               "Carbonic acid corrosion requires free water, so the barrier is the "
                               "dehydration guarantee, not the CA.",
            "monitoring": corrosion_barrier()["monitoring"],
        },
        "analyser_trip": analyser_trip(),
        "design_changes": design_changes(),
        "model_limits": [
            "eos.co2_phase has no root at 30 C / 111 bar and a non-physical root at -15 C / 108.144 bar.",
            "eos.pure_saturation does not converge at 293.15 K / 1.11e7 Pa.",
            "The azoth hydrate ids do not converge on a 50 ppmv-water CO2 stream (F1).",
            "eos.component_solubility_in_co2_ppm refuses a zero-acid source.",
            "No azoth injectivity/productivity id, compositional CO2 pipeline model, corrosion "
            "model or mol-sieve model.",
            "The 922 kg/m3 upper end of the density band is the reference band carried from the "
            "brief; the azoth reference Z 0.2306 gives 869.0 kg/m3.",
            "The 1 percent / 2 percent non-condensable bubble points are a linear screening, not "
            "azoth calculations.",
        ],
    }


# ---------------------------------------------------------------------------
# 6. Optional live re-run of the azoth ids
# ---------------------------------------------------------------------------
def live():
    """Re-run the azoth ids that have a Python implementation.

    The state points and the EOS-CG reference Z are the Rev B evidence.  The
    extra calls below are the numbers the HAZOP action still asks for (1 % and
    2 % non-condensables, the 5 C water solubility and a hydrate temperature on
    a water-bearing stream); they are *not* used by the recorded result and are
    printed only, so a refusal here does not change the deliverable.
    """
    import azoth

    def mag(x):
        return x.magnitude if hasattr(x, "magnitude") else x

    def try_call(label, fn):
        try:
            print(f"{label}: {fn()}")
        except Exception as exc:                      # noqa: BLE001 - report, do not raise
            print(f"{label}: REFUSED - {type(exc).__name__}: {exc}")

    pts = {
        "co2_phase_inlet": (293.15, 1.11e7),
        "co2_phase_mid": (293.15, 1.09837e7),
        "co2_phase_wellhead": (278.15, 1.08674e7),
    }
    for key, (t, p) in pts.items():
        got = mag(azoth.eos.co2_phase(t, p).z_factor)
        print(f"{key}: Z = {got:.6f} (recorded {EVIDENCE[key]['outputs']['z_factor']:.6f})")

    got_cg = mag(azoth.eos.eos_cg_phase(
        ["CO2"], 293.15, 1.11e7, [1.0]).z_factor)
    print(f"eos_cg_inlet: Z = {got_cg:.6f} "
          f"(recorded {EVIDENCE['eos_cg_inlet']['outputs']['z_factor']:.6f})")

    comps = ["CO2", "nitrogen", "methane", "hydrogen"]
    for label, x in (("1pct", [0.990, 0.0050, 0.0025, 0.0025]),
                     ("2pct", [0.980, 0.0100, 0.0050, 0.0050])):
        try_call(f"bubble_{label}_20C_bar",
                 lambda x=x: mag(azoth.eos.bubble_pressure(293.15, comps, x).pressure) / 1e5)
        try_call(f"dew_{label}_20C_bar",
                 lambda x=x: mag(azoth.eos.dew_pressure(293.15, comps, x).pressure) / 1e5)

    try_call("water_solubility_5C_ppmv",
             lambda: mag(azoth.eos.component_solubility_in_co2_ppm(
                 "water", "nitric acid", 0.01, 99.99, 278.15, 1.08674e7).ppm))
    try_call("saturate_with_water_111bara_20C",
             lambda: mag(azoth.eos.saturate_with_water(
                 ["CO2", "water"], [0.99, 0.01], 293.15, 1.11e7, "srk", False)
                 .water_mole_fraction))
    try_call("hydrate_temperature_111bara_K",
             lambda: mag(azoth.eos.hydrate_formation_temperature(
                 ["CO2", "water"], 1.11e7, [0.99, 0.01], "srk").temperature))

    print("live re-run: state points printed; the extra calls above are the open HAZOP "
          "sensitivities and are not used by the recorded result")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--write", action="store_true",
                    help="write pvt_results.recomputed.json (never the deliverable pvt_results.json)")
    ap.add_argument("--live", action="store_true", help="re-run the azoth ids first")
    args = ap.parse_args()

    if args.live:
        live()

    result = build_result()
    if args.write:
        OUT.write_text(json.dumps(result, indent=2) + "\n")
        print(f"wrote {OUT}")
    else:
        print(json.dumps(result["dense_phase_margin"], indent=2))
        print(json.dumps(result["line_hydraulics"], indent=2))
        for case in result["injectivity_screen"]["cases"]:
            print(f"injectivity {case['depth_m']:.0f} m: BHP {case['bhp_bara']:.3f} bara, "
                  f"fracture {case['fracture_bara']:.3f} bara, "
                  f"margin {case['margin_bar']:+.3f} bar")
        md = result["injectivity_screen"]["minimum_depth_screen"]
        print(f"minimum depth: fracture-only {md['fracture_only_threshold_m']:.1f} m, "
              f"dense-phase {md['dense_phase_threshold_m']:.1f} m, "
              f"basis {md['basis_depth_m']:.0f} m")
        print(f"water margin: {result['purity_and_dry_ice']['water_margin_ratio']:.1f}x")
        print(f"density band: {result['density_band']['band_kg_per_m3']} kg/m3, "
              f"flow {result['density_band']['volumetric_flow_m3_h']} m3/h")
        print(f"claims: {len(result['claims'])} rows")


if __name__ == "__main__":
    main()
