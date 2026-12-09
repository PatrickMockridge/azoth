"""AZ-FEED-09 / Q6 rev B — cost and schedule consequences of the HAZOP (hazop/worksheet.json).

Rev A (this file's predecessor) costed the frozen design: 10 equipment items, a 48-week plan,
339.3 MUSD installed, 34.17 MUSD/y OPEX, 2 135 USD/t H2 on an OPEX-only reading and 4 295 USD/t H2
levelised.  Rev B costs what the independent HAZOP says is missing, and answers four questions:

  Q1  what does each HAZOP design change cost, at AACE class 4, and what is the new total
      installed CAPEX?
  Q2  what does it do to the 48-week FEED-to-energisation plan and where is the new critical path?
  Q3  what is the levelised cost per t H2 (capital + OPEX, not OPEX alone) and the levelised
      cost per t CO2 captured, before and after?
  Q4  what does the fired auxiliary boiler do to the 90 % capture claim?

Every physical and cost number comes from an azoth calculation; the study's own prices, hours,
vendor allowances and engineering splits are named ASSUMPTION with an id and their effect, as
the package's convention requires.  Every cost is a screening number: AACE Class 4, basis year
2025 USD, CEPCI 810, UK/Scotland onshore location factor 1.15 (A16/A17).  None of it is a
quotation.

Run from case-studies/azoth-feed-09 in the repository venv:

    ../../.venv/bin/python model/field_cost.py            # reproduces the committed record
    ../../.venv/bin/python model/field_cost.py --azoth    # re-costs the new items with azoth
    ../../.venv/bin/python model/field_cost.py --write    # regenerate field_results.json

The default path is the transcribed class-4 record this file's results are committed from, so a
re-run prints the same delta, total, levelised costs and duration and compares them with
field_results.json line by line.  It reads only feed09_basis.json, so it cannot fail on a model
file's missing block.  `--azoth` re-issues the equipment and facility estimators on the same rows
and prints the difference.

Provenance of the numbers this file records
-------------------------------------------
* baseline CAPEX/OPEX/levelised, rev A: process.equipment_cost_estimate (10 rows) and
  process.topsides_facility_cost (10 rows), partially_verified, transcribed in
  field_results.json and unchanged here.
* new items, azoth path: process.equipment_cost_estimate on 6 rows (E-103, one convection
  preheat coil, one LP steam coil, V-306, V-201 old and new) and process.topsides_facility_cost
  on the 16 rows; V-306's size comes from process.separator.
* new items, record (the default path): the package's own class-4 item costs, scaled by the
  shell-and-tube area exponent 0.6 (Turton) or on weight, times the package's own
  installed/module ratio 3.4119.  Every such row is marked
  "derived: arithmetic on process.equipment_cost_estimate outputs".  This is what
  field_results.json carries.
* allowances (auxiliary boiler, flare package, detection, dense-phase device, fatigue
  assessment, CFD study): ASSUMPTION, no azoth kind exists for any of them.  Each names its
  unit basis and its +/- band.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

BASIS = json.loads((HERE / "feed09_basis.json").read_text())

# ---------------------------------------------------------------------------
# 0. frozen basis and the rev-A baseline (cited, never re-derived)
# ---------------------------------------------------------------------------
NG_LHV_MW = BASIS["plant"]["ng_lhv_mw"]["value"]                 # 100.0 MW LHV
H2_T_H = BASIS["psa"]["h2_product_basis_t_per_h"]["value"]       # 2.0 t/h product basis
CO2_CAPTURED_T_H = BASIS["plant"]["co2_captured_t_per_h"]["value"]  # 18.124
CO2_EMITTED_T_H = BASIS["plant"]["co2_emitted_t_per_h"]["value"]    # 2.014
CO2_TOTAL_T_H = BASIS["plant"]["co2_total_t_per_h"]["value"]        # 20.137

HOURS = 8000.0                      # A03: 91.3 % availability
NG_USD_PER_GJ = 6.0                 # A01
LOCATION_FACTOR = 1.15              # A17
DISCOUNT_RATE = 0.08                # A04
PROJECT_YEARS = 20                  # A04
CRF = DISCOUNT_RATE * (1 + DISCOUNT_RATE) ** PROJECT_YEARS / (
    (1 + DISCOUNT_RATE) ** PROJECT_YEARS - 1.0)                 # 0.101853

BASE_TOTAL_INSTALLED_MUSD = 339.301103816     # process.topsides_facility_cost, rev A
BASE_MODULE_MUSD = 99.444812749               # process.equipment_cost_estimate, rev A
BASE_OPEX_MUSD = 34.165203548                 # rev A OPEX table
BASE_CAPITAL_CHARGE_MUSD = BASE_TOTAL_INSTALLED_MUSD * CRF
INSTALLED_PER_MODULE = BASE_TOTAL_INSTALLED_MUSD / BASE_MODULE_MUSD   # 3.4119, A28

# ---------------------------------------------------------------------------
# 0b. the converged 111.30 MW basis (model/basis_solve.json) and its re-price
# ---------------------------------------------------------------------------
# The rev-B CAPEX (360.86 MUSD installed) was priced on the 100 MW equipment set: 10 items at
# 5.556 t/h of reformer feed and 1.852 t/h of fuel. The converged basis carries 11.3 % more
# gas (5.632 t/h process + 2.612 fuel), so the installed total is re-scaled with the Turton
# six-tenths capacity exponent on the gas rate, the method the Rev B documents quote for their
# ~385 MUSD figure ("a six-tenths re-scale gives about 385 MUSD, inside the class-4 band").
# It is a screening re-scale of an existing class-4 estimate, not a new estimate: the reformer
# is still priced as a reactor, not a fired furnace (a floor), and the class-4 band moves with
# the total, not with the delta (A37).
REBASIS = {
    "total_ng_mw": 111.30,                # the converged root
    "priced_total_ng_mw": 100.0,          # the frozen basis the rev-B CAPEX was priced on
    "capacity_exponent": 0.6,             # Turton six-tenths (A37)
    "co2_total_t_per_h": 22.414,          # process_hmb co2.total_t_per_h
    "co2_captured_t_per_h": 20.173,
    "co2_total_priced_t_per_h": 20.137,   # feed09_basis.json plant.co2_total_t_per_h
    "co2_captured_priced_t_per_h": 18.124,
    "electricity_mw": 4.418,              # 4.185 + 0.183 (CO2 train) + 0.012 (H2) + 0.038 (amine pumps)
    "electricity_mw_priced": 4.185,
    "h2_t_per_h": 2.0,
    "rev_b_opex_musd": 37.156,            # the rev-B OPEX this file computes (100 MW priced)
    "rev_b_capex_musd": 360.86,
    "docs_opex_musd": 39.6,               # basis_solve.json cost.opex_musd_per_year
}
REBASIS["ratio"] = REBASIS["total_ng_mw"] / REBASIS["priced_total_ng_mw"]          # 1.113
REBASIS["scale_factor"] = REBASIS["ratio"] ** REBASIS["capacity_exponent"]         # 1.066346

# the 10 rev-A rows, verbatim from the rev-A script (the baseline the HAZOP read)
EQUIPMENT_BASE = [
    {"equipment": "reactor", "name": "SMR reformer (furnace and tubes)",
     "vessel_diameter": 3.0, "vessel_length": 12.0, "catalyst_mass": 40000.0,
     "catalyst_cost_per_kg": 25.0, "number_of_beds": 1, "material": "inconel",
     "max_design_pressure": 30.0, "weight_total": 600000.0, "mechanical_design_present": True},
    {"equipment": "reactor", "name": "HTS shift reactor",
     "vessel_diameter": 2.6, "vessel_length": 6.0, "catalyst_mass": 25000.0,
     "catalyst_cost_per_kg": 12.0, "number_of_beds": 1, "max_design_pressure": 30.0,
     "weight_total": 45000.0, "mechanical_design_present": True},
    {"equipment": "reactor", "name": "LTS shift reactor",
     "vessel_diameter": 2.4, "vessel_length": 5.5, "catalyst_mass": 20000.0,
     "catalyst_cost_per_kg": 18.0, "number_of_beds": 1, "max_design_pressure": 30.0,
     "weight_total": 35000.0, "mechanical_design_present": True},
    {"equipment": "heat_exchanger", "name": "Waste heat boiler",
     "area": 1200.0, "duty": 35000.0, "exchanger_type": "shell-tube", "material": "ss316l",
     "max_design_pressure": 30.0, "weight_total": 80000.0, "mechanical_design_present": True},
    {"equipment": "absorber", "name": "Syngas amine absorber",
     "diameter": 2.6, "height": 32.0, "packing_height": 18.0, "number_of_stages": 12,
     "include_reboiler": True, "reboiler_duty": 10000.0, "material": "ss316l",
     "max_design_pressure": 30.0, "weight_total": 120000.0, "mechanical_design_present": True},
    {"equipment": "absorber", "name": "Flue-gas amine absorber",
     "diameter": 6.5, "height": 45.0, "packing_height": 25.0, "number_of_stages": 15,
     "include_reboiler": True, "reboiler_duty": 8300.0, "material": "ss316l",
     "max_design_pressure": 2.0, "weight_total": 300000.0, "mechanical_design_present": True},
    {"equipment": "psa", "name": "PSA hydrogen purification", "sorbent": "zeolite_13x",
     "sorbent_mass_per_bed": 12000.0, "number_of_beds": 6, "bed_diameter": 2.2,
     "bed_length": 4.0, "include_balance_of_plant": True, "max_design_pressure": 31.0,
     "weight_total": 150000.0, "mechanical_design_present": True},
    {"equipment": "compressor", "name": "H2 product compressor", "power": 870.0,
     "compressor_type": "reciprocating", "driver_type": "electric-motor",
     "include_driver": True, "include_intercoolers": True, "material": "ss316l",
     "max_design_pressure": 80.0, "weight_total": 25000.0, "mechanical_design_present": True},
    {"equipment": "compressor", "name": "CO2 compressor train (4 stages)",
     "power": 1814.6, "compressor_type": "centrifugal", "driver_type": "electric-motor",
     "include_driver": True, "include_intercoolers": True, "max_design_pressure": 130.0,
     "weight_total": 60000.0, "mechanical_design_present": True},
    {"equipment": "column", "name": "CO2 dehydration (molecular sieve)",
     "column_type": "packed", "packing_type": "structured", "diameter": 1.2, "height": 8.0,
     "packing_height": 5.0, "include_reboiler": False, "material": "ss316l",
     "max_design_pressure": 130.0, "weight_total": 15000.0, "mechanical_design_present": True},
]
WEIGHT_BASE = [600000.0, 45000.0, 35000.0, 80000.0, 120000.0, 300000.0, 150000.0, 25000.0,
               60000.0, 15000.0]
TOPSIDES_TYPE = {"reactor": "Vessels", "exchanger": "Heat Exchangers", "absorber": "Columns",
                 "psa-cascade": "Vessels", "compressor": "Compressors", "column": "Columns",
                 "vessel": "Vessels", "separator": "Vessels"}
TOPSIDES_ARGS = dict(facility_type="onshore", project_context="greenfield",
                     location_factor=LOCATION_FACTOR, estimate_class=4,
                     include_utilities_and_offsites=True, project_contingency_factor=0.15,
                     owner_cost_factor=0.10)

# ---------------------------------------------------------------------------
# 1. the HAZOP design-change register — items, sizes, cost basis
# ---------------------------------------------------------------------------
# Each item names the HAZOP row(s) that raise it, the size it is costed at and the basis of that
# size.  The size arithmetic is in the note; the cost is either an azoth call (row entry in
# NEW_EQUIPMENT) or an ASSUMPTION allowance with a unit rate.
HAZOP_ITEMS = [
    {"id": "D1", "rows": ["HAZ-13", "HAZ-12", "HAZ-17"],
     "item": "E-103 feed/effluent exchanger (6.0 MW) and reformer convection feed-preheat coil "
             "(2.943 MW): the 8.943 MW the energy closure is short",
     "size_note": "E-103: 18.55 t/h reaction steam + 7.4 t/h NG = 26 t/h mixed feed heated "
                  "298->533 K; U 50 W/m2K, LMTD 503 K, Ft 0.95 -> 251 m2, +10 % = 275 m2.  "
                  "Convection coil: 2.943 MW, flue 1050->600 C, U 25 W/m2K, LMTD 478 K -> "
                  "246 m2 = 250 m2.",
     "module": {"e103": 0.6268, "feed_coil": 0.5919},
     "allowances": [("Reformer convection-bank addition (ductwork, supports, stack, burner "
                     "trim) in the reformer vendor's scope", 2.500)]},
    {"id": "D2", "rows": ["HAZ-53"],
     "item": "LP steam coil in the convection section (4.60 MW, 7.74 t/h) and a fired auxiliary "
             "boiler for the balance (20.49 t/h of the 28.23 t/h)",
     "size_note": "convection coil: flue 600->250 C, U 35 W/m2K, LMTD 195 K -> 674 m2 = 700 m2. "
                  "Boiler: 28.23 - 7.74 = 20.49 t/h at 2.14 GJ/t = 12.18 MW thermal.",
     "module": {"lp_coil": 1.0977},
     "allowances": [("Packaged gas-fired auxiliary boiler, 21 t/h, 12.2 MW", 2.970)]},
    {"id": "D3", "rows": ["HAZ-54", "HAZ-55"],
     "item": "V-306 knockout drum ahead of the two-phase PSV and the re-sized LP flare package",
     "size_note": "V-306: 6.681 kg/s two-phase at 37.41 bara / 313.15 K; Souders-Brown K 0.107 "
                  "m/s (the package's A-11 basis) -> u 0.68 m/s, 0.210 m3/s -> 0.63 m required, "
                  "0.9 m selected, 3.5 m T/T, 40 barg design, 5 t.",
     "module": {"v306": 0.2755},
     "allowances": [("LP flare package: tip, 60 m stack, ignition, KO drum and radiation study "
                     "for 26 052 kg/h", 4.200)]},
    {"id": "D4", "rows": ["HAZ-43"],
     "item": "CO2 dehydration upgrade from <50 ppmv to <30 ppmv water (V-201)",
     "size_note": "13.64 kg/h water x 8 h / (20 kg water per 100 kg sieve) = 545 kg sieve/bed at "
                  "650 kg/m3 = 0.839 m3; a 40 % mass-transfer-zone margin for the <30 ppmv "
                  "guarantee gives 1.17 m3/bed -> 2.35 m3 total against 1.68 m3: 1.35 m x 9.5 m "
                  "with 7.0 m of sieve.",
     "module": {"v201_delta": 0.2215},
     "allowances": [("Water analyser after V-201 with a trip to the vent", 0.150)]},
    {"id": "D5", "rows": ["HAZ-58"],
     "item": "H2 detection and UV/IR flame-detection package (analyser house, compressor "
             "enclosure, PSA valve skid)",
     "size_note": "32 point H2 detectors, 14 UV/IR flame detectors, one F&G panel, engineering "
                  "and 60 % installation.",
     "module": {},
     "allowances": [("H2 detection and UV/IR package", 0.690)]},
    {"id": "D6", "rows": ["HAZ-56"],
     "item": "CO2 dense-phase relief device on X-301 (vendor-qualified, dry-ice assessed)",
     "size_note": "134 bara dense phase; kappa 14.30 and Z 0.254 bar the API 520 gas equation.",
     "module": {},
     "allowances": [("Dense-phase relief device and qualification", 0.850)]},
    {"id": "D7", "rows": ["HAZ-40"],
     "item": "PSA bed fatigue assessment to ASME VIII-2 Part 5 and B31.12 (262 800 cycles/y)",
     "size_note": "third-party cyclic assessment, 8 weeks.",
     "module": {},
     "allowances": [("PSA fatigue assessment", 0.250)]},
    {"id": "D8", "rows": ["HAZ-58"],
     "item": "Buoyancy-aware CFD dispersion study and detector siting",
     "size_note": "10 weeks; the Gaussian 31.9 m and 5.40 m are SCREENING and are not layout "
                  "distances.",
     "module": {},
     "allowances": [("CFD dispersion study", 0.350)]},
]

NEW_EQUIPMENT = [
    {"equipment": "heat_exchanger", "name": "E-103 feed/effluent exchanger", "area": 275.0,
     "duty": 6000.0, "exchanger_type": "shell-tube", "material": "ss316l",
     "max_design_pressure": 30.0, "weight_total": 14000.0, "mechanical_design_present": True},
    {"equipment": "heat_exchanger", "name": "Convection feed-preheat coil", "area": 250.0,
     "duty": 2943.0, "exchanger_type": "shell-tube", "material": "ss316l",
     "max_design_pressure": 30.0, "weight_total": 12000.0, "mechanical_design_present": True},
    {"equipment": "heat_exchanger", "name": "LP steam coil", "area": 700.0, "duty": 4600.0,
     "exchanger_type": "shell-tube", "material": "ss316l", "max_design_pressure": 12.0,
     "weight_total": 28000.0, "mechanical_design_present": True},
    {"equipment": "separator", "name": "V-306 knockout drum", "inner_diameter": 0.9,
     "tangent_length": 3.5, "mechanical_design_present": True, "max_design_pressure": 40.0,
     "weight_total": 5000.0, "material": "carbon_steel"},
    {"equipment": "column", "name": "CO2 dehydration V-201 (existing, 50 ppmv)",
     "column_type": "packed", "packing_type": "structured", "diameter": 1.2, "height": 8.0,
     "packing_height": 5.0, "include_reboiler": False, "material": "ss316l",
     "max_design_pressure": 130.0, "weight_total": 15000.0, "mechanical_design_present": True},
    {"equipment": "column", "name": "CO2 dehydration V-201 (upgraded, 30 ppmv)",
     "column_type": "packed", "packing_type": "structured", "diameter": 1.35, "height": 9.5,
     "packing_height": 7.0, "include_reboiler": False, "material": "ss316l",
     "max_design_pressure": 130.0, "weight_total": 17000.0, "mechanical_design_present": True},
]
WEIGHT_NEW = [14000.0, 12000.0, 28000.0, 5000.0, 15000.0, 17000.0]

# factored TMC, keyed like HAZOP_ITEMS["module"], used when azoth is unavailable
FACTORED_MODULE = {"e103": 0.6268, "feed_coil": 0.5919, "lp_coil": 1.0977, "v306": 0.2755,
                   "v201_delta": 0.2215}

# ---------------------------------------------------------------------------
# 2. ASSUMPTIONS this revision adds (A18-A36)
# ---------------------------------------------------------------------------
ASSUMPTIONS_NEW = [
    {"id": "A18", "name": "heat-integration split of the 8.943 MW gap", "value": 8.943,
     "unit": "MW", "effect": "E-103 6.000 MW + convection feed coil 2.943 MW; the split moves "
     "the exchanger areas and +/- 0.3 MUSD of installed cost"},
    {"id": "A19", "name": "flue-gas heat available in the convection section", "value": 45.0,
     "unit": "t/h at 1050 C, cp 1.15 kJ/kg/K", "effect": "~12.8 MW between 1050 and 160 C; the "
     "feed coil takes 2.94 MW (1050-600 C) and the LP coil 4.60 MW (600-250 C)"},
    {"id": "A20", "name": "flue-gas heat the convection section may NOT take", "value": 0.0,
     "unit": "MW beyond A18", "effect": "the 0.80 fired efficiency already counts that heat as "
     "lost; taking it twice is the double count the HAZOP flags (HAZ-53)"},
    {"id": "A21", "name": "LP steam split and boiler efficiency", "value": 0.90, "unit": "-",
     "effect": "coil 7.74 t/h of the 28.23 t/h; boiler 20.49 t/h = 12.18 MW thermal = 13.53 MW "
     "fuel; +/- 5 points of efficiency moves the fuel 0.13 MUSD/y"},
    {"id": "A22", "name": "auxiliary boiler CAPEX", "value": 145.0, "unit": "kUSD per t/h",
     "effect": "2.97 MUSD installed at 20.5 t/h; a firm 28.2 t/h boiler is +0.9 MUSD"},
    {"id": "A23", "name": "flare package CAPEX", "value": 161.0, "unit": "USD per kg/h",
     "effect": "4.20 MUSD installed for the 26 052 kg/h LP header (the package's 0.5 MUSD/y "
     "allowance is converted to a costed package, not removed)"},
    {"id": "A24", "name": "H2 detection unit rates", "value": 2800.0, "unit": "USD per point "
     "detector", "effect": "32 point detectors at 2 800, 14 UV/IR at 6 500, panel 250 000, "
     "engineering 150 000, installation 60 % = 0.690 MUSD"},
    {"id": "A25", "name": "dense-phase relief device", "value": 0.85, "unit": "MUSD",
     "effect": "rupture disc plus restriction orifice plus cold vent and qualification"},
    {"id": "A26", "name": "engineering studies", "value": 0.60, "unit": "MUSD",
     "effect": "fatigue assessment 0.25 + CFD dispersion 0.35"},
    {"id": "A27", "name": "exchange-area cost exponent and vessel rate", "value": 0.6,
     "unit": "-", "effect": "TMC scales as A^0.6 (Turton); V-306 at 55.1 USD/kg from the "
     "package's own CO2 dehydration vessel"},
    {"id": "A28", "name": "installed/module ratio for incremental items", "value": 3.4119,
     "unit": "-", "effect": "the rev-A package's own 339.301/99.445; +/- 0.2 on the ratio moves "
     "the module-scaled part of the delta +/- 0.56 MUSD"},
    {"id": "A29", "name": "maintenance on incremental scope", "value": 0.04,
     "unit": "fraction of added module cost", "effect": "0.113 MUSD/y; 2 % of the installed "
     "allowances adds 0.224 MUSD/y"},
    {"id": "A30", "name": "insurance and G&A on incremental CAPEX", "value": 0.01,
     "unit": "fraction of installed CAPEX", "effect": "0.216 MUSD/y"},
    {"id": "A31", "name": "detection package maintenance and calibration", "value": 0.10,
     "unit": "MUSD/y", "effect": "one line; +/- 50 % is 0.05 MUSD/y"},
    {"id": "A32", "name": "flue-gas CO2 factor", "value": 56.0, "unit": "kg CO2/GJ",
     "effect": "A01's own factor; the boiler's 389 606 GJ/y is 21 818 t CO2/y = 2.73 t/h"},
    {"id": "A33", "name": "boiler flue route", "value": 0.0, "unit": "-",
     "effect": "base case vents the boiler flue: 90.0 % -> 79.3 % overall capture.  Routing it "
     "to the flue amine needs a 23 % larger boiler (geometric loop, 16.6 MW fuel)"},
    {"id": "A34", "name": "class-4 band on the delta", "value": [-0.30, 0.50], "unit": "-",
     "effect": "21.56 MUSD delta carries 15.1-32.3 MUSD; the new total 354.4-371.6 MUSD"},
    {"id": "A35", "name": "levelised-cost convention", "value": 0.101853, "unit": "CRF",
     "effect": "8 % over 20 y on total installed CAPEX plus the full OPEX; no escalation, no "
     "working capital, no owner's contingency beyond the project stack"},
    {"id": "A36", "name": "schedule lags", "value": 1.0, "unit": "week", "effect": "the "
     "rebuilt network reproduces the frozen 48-week plan exactly, then adds the new items"},
    {"id": "A37", "name": "re-price method for the 111.30 MW basis", "value": 0.6,
     "unit": "-", "effect": "installed CAPEX scales as (111.30/100)^0.6 = 1.06635 on the gas "
     "rate (Turton six-tenths): 360.86 -> 384.80 MUSD. A screening re-scale of an existing "
     "class-4 estimate, not a new estimate; the reformer is still priced as a reactor (a floor) "
     "and the band is +/- 30/50 % on the total"},
    {"id": "A38", "name": "OPEX re-base convention at 111.30 MW", "value": 1.113,
     "unit": "gas ratio", "effect": "gas, electricity, amine and T&S scale with the quantity; "
     "maintenance and insurance with the re-priced CAPEX; catalyst, labour, flare, boiler fuel "
     "and the HAZOP delta are held at their rev-B values (O-8). The total is 40.12 MUSD/y "
     "against the 39.6 the basis solve quotes"},
]

# ---------------------------------------------------------------------------
# 3. the rebuilt schedule (weeks; start = max over preds of (pred finish + lag))
# ---------------------------------------------------------------------------
# Lags are back-fitted from the frozen baseline so the rebuild reproduces it exactly
# (A36); the new and extended activities carry their own declared lags.  Critical-path
# membership is decided after the forward pass, not asserted.
SCHEDULE = [
    # id, name, duration, preds [(id, lag)], changed
    ("A01", "FEED close-out and design freeze (P&IDs, datasheets, line list)", 4, [], ""),
    ("A02", "Long-lead PO: reformer tubes, manifolds, catalyst + the convection bank", 6,
     [("A01", 2)], "extended 4 -> 6 weeks for the convection-bank and E-103 scope"),
    ("A03", "Long-lead PO: PSA package (22-week lead)", 4, [("A01", 2)], ""),
    ("A04", "Long-lead PO: CO2 compressor train, 4 stages (26-week lead)", 4, [("A01", 2)], ""),
    ("A05", "Long-lead PO: syngas and flue-gas amine packages (24-week lead)", 4,
     [("A01", 2)], ""),
    ("A06", "Detailed engineering: civil, structural, piping, E&I", 20,
     [("A01", 0), ("A30", 0)],
     "extended 16 -> 20 weeks for 8 new packages"),
    ("A07", "HAZOP, LOPA and SIL assignment (10 nodes) and the 12 basis-invalidating actions", 8,
     [("A01", 4)], "extended 4 -> 8 weeks"),
    ("A08", "Environmental permit application (SEPA) and COMAH notification", 12, [("A01", 0)],
     ""),
    ("A09", "PSR notification, H2 and CO2 pipeline design and route survey", 18, [("A01", 2)],
     ""),
    ("A10", "Civil works, piling and foundations", 12, [("A06", -4), ("A08", 0)], ""),
    ("A11", "Steel erection and equipment setting (reformer, columns, PSA)", 10,
     [("A10", -2), ("A22", -4), ("A24", -4)], ""),
    ("A12", "Piping erection and mechanical completion", 10, [("A11", 4), ("A21", -6)], ""),
    ("A13", "E&I installation, loop checks and function testing", 8, [("A11", 8)], ""),
    ("A14", "Vendor commissioning: reformer, shift, amine, PSA", 8, [("A12", 6)], ""),
    ("A15", "CO2 compressor and H2 compressor run-in (API 617 checks)", 6,
     [("A12", 8), ("A04", 26), ("A26", -8), ("A27", -8)], ""),
    ("A16", "CO2 export pipeline tie-in and dense-phase readiness", 8, [("A09", 12)], ""),
    ("A17", "Nitrogen leak test, drying, inerting and gas freeing", 4,
     [("A12", 0), ("A13", -2), ("A23", 0), ("A28", 0)], ""),
    ("A18", "First gas, reformer heat-up and catalyst reduction/activation", 3,
     [("A14", -3), ("A17", -3)], ""),
    ("A19", "Energisation, performance test at 2.0 t/h, 90 % capture and the LP steam balance",
     3, [("A15", 0), ("A18", 0)], "extended 2 -> 3 weeks for the steam and detection tests"),
    ("A20", "Handover, punch-list close-out and ramp-up", 2, [("A19", 0)], ""),
    # --- new activities, rev B
    ("A21", "E-103 feed/effluent exchanger: PO and fabrication (30-week lead)", 30,
     [("A01", 4)], "new"),
    ("A22", "Reformer convection bank + LP steam coil: vendor redesign and delivery (26 weeks)",
     26, [("A02", 0)], "new"),
    ("A23", "Auxiliary boiler package: PO and delivery (22 weeks)", 22, [("A01", 4)], "new"),
    ("A24", "V-306 knockout drum: fabrication and delivery (16 weeks)", 16, [("A01", 6)], "new"),
    ("A25", "Flare package: vendor design, fabrication and delivery (24 weeks)", 24,
     [("A01", 6)], "new"),
    ("A26", "V-201 dehydration upgrade: vendor design and delivery (24 weeks)", 24,
     [("A01", 4)], "new"),
    ("A27", "CO2 dense-phase relief device: vendor qualification and delivery (20 weeks)", 20,
     [("A01", 6)], "new"),
    ("A28", "H2 detection and UV/IR package: design, procurement, FAT (14 weeks)", 14,
     [("A01", 6)], "new"),
    ("A29", "PSA fatigue assessment (VIII-2 Pt 5 / B31.12 cyclic, 8 weeks)", 8,
     [("A01", 4)], "new"),
    ("A30", "CFD dispersion study (buoyancy-aware) and detector siting (10 weeks)", 10,
     [("A01", 2)], "new"),
    ("A31", "Flare package erection, relief and detection commissioning", 8, [("A25", 0)],
     "new"),
]
BASELINE_CRITICAL = ["A01", "A06", "A10", "A11", "A12", "A18", "A19", "A20"]

# Link kinds.  The frozen plan is written with overlaps ("piping starts 4 weeks into steel
# erection"), so its links are start-to-start; a delivery or an "installed before" gate is
# finish-to-start; the CFD study is a finish-to-finish gate on layout release.  Every pair not
# listed is finish-to-start with a non-negative lag, which is a normal FS link.
LAG_KIND = {
    ("A01", "A02"): "SS", ("A01", "A03"): "SS", ("A01", "A04"): "SS", ("A01", "A05"): "SS",
    ("A11", "A12"): "SS", ("A11", "A13"): "SS", ("A12", "A14"): "SS", ("A12", "A15"): "SS",
    ("A30", "A06"): "FF",
}

# the frozen 20-activity network (report/schedule.md rev A), for the reproduction check
SCHEDULE_BASE = [
    ("A01", "FEED close-out and design freeze", 4, []),
    ("A02", "Long-lead PO: reformer tubes, manifolds and catalyst", 4, [("A01", 2)]),
    ("A03", "Long-lead PO: PSA package", 4, [("A01", 2)]),
    ("A04", "Long-lead PO: CO2 compressor train", 4, [("A01", 2)]),
    ("A05", "Long-lead PO: syngas and flue-gas amine packages", 4, [("A01", 2)]),
    ("A06", "Detailed engineering: civil, structural, piping, E&I", 16, [("A01", 0)]),
    ("A07", "HAZOP, LOPA and SIL assignment", 4, [("A01", 4)]),
    ("A08", "Environmental permit application and COMAH notification", 12, [("A01", 0)]),
    ("A09", "PSR notification, H2 and CO2 pipeline design and route survey", 18, [("A01", 2)]),
    ("A10", "Civil works, piling and foundations", 12, [("A06", -4), ("A08", 0)]),
    ("A11", "Steel erection and equipment setting", 10, [("A10", -2)]),
    ("A12", "Piping erection and mechanical completion", 10, [("A11", 4)]),
    ("A13", "E&I installation, loop checks and function testing", 8, [("A11", 8)]),
    ("A14", "Vendor commissioning", 8, [("A12", 6)]),
    ("A15", "Compressor run-in", 6, [("A12", 8)]),
    ("A16", "CO2 export pipeline tie-in", 8, [("A09", 12)]),
    ("A17", "Nitrogen leak test, drying, inerting", 4, [("A12", 0), ("A13", -2)]),
    ("A18", "First gas, reformer heat-up and catalyst reduction", 3,
     [("A14", -3), ("A17", -3)]),
    ("A19", "Energisation and performance test", 2, [("A15", 0), ("A18", 0)]),
    ("A20", "Handover and punch-list close-out", 2, [("A19", 0)]),
]


def forward_pass(rows_in=None):
    """Forward pass over FS/SS links, then a backward pass for the total float.

    A negative lag is an overlap the frozen plan already carries; it is back-fitted so the
    rebuild reproduces the baseline rather than re-deciding it (A36).
    """
    rows_in = rows_in or SCHEDULE
    norm = [r + ("",) if len(r) == 4 else r for r in rows_in]
    by_id = {r[0]: r for r in norm}

    def kind(pred, succ):
        return LAG_KIND.get((pred, succ), "FS")

    finish, start, remaining = {}, {}, [r[0] for r in norm]
    while remaining:
        progressed = False
        for aid in list(remaining):
            _, _, dur, preds, _ = by_id[aid]
            if any(p not in finish for p, _ in preds):
                continue
            bounds = []
            for p, lag in preds:
                k = kind(p, aid)
                if k == "FS":
                    bounds.append(finish[p] + lag)
                elif k == "SS":
                    bounds.append(start[p] + lag)
                # FF constrains the finish, checked below
            s = 0 if not bounds else max(bounds)
            start[aid], finish[aid] = s, s + dur
            remaining.remove(aid)
            progressed = True
        if not progressed:
            raise RuntimeError("schedule has a cycle or an unknown predecessor")
    for aid, _, _, preds, _ in norm:
        for p, lag in preds:
            if kind(p, aid) == "FF" and finish[aid] < finish[p] + lag:
                raise RuntimeError(f"FF link {p}->{aid} is violated")
    duration = max(finish.values())
    successors = {r[0]: [] for r in norm}
    for aid, _, _, preds, _ in norm:
        for p, lag in preds:
            successors[p].append((aid, kind(p, aid), lag))
    late_finish = {a: duration for a in finish}
    late_start = {a: duration - by_id[a][2] for a in finish}
    for aid in sorted(finish, key=lambda a: -finish[a]):
        lf_bounds = []
        if not successors[aid]:
            lf_bounds.append(duration)
        for s, k, lag in successors[aid]:
            if k == "FS":
                lf_bounds.append(late_start[s] - lag)
            elif k == "FF":
                lf_bounds.append(late_finish[s] - lag)
            else:                                   # SS bounds the late start
                lf_bounds.append(late_start[s] - lag + by_id[aid][2])
        late_finish[aid] = min(lf_bounds)
        late_start[aid] = late_finish[aid] - by_id[aid][2]
    rows, zero_float = [], []
    for aid, name, dur, preds, changed in norm:
        total_float = late_finish[aid] - finish[aid]
        if total_float == 0:
            zero_float.append(aid)
        rows.append({"id": aid, "activity": name, "start_week": start[aid],
                     "duration_weeks": dur, "finish_week": finish[aid],
                     "predecessors": [p for p, _ in preds],
                     "total_float_weeks": total_float, "changed": changed})
    zero_float.sort(key=lambda a: start[a])
    return rows, duration, zero_float


# ---------------------------------------------------------------------------
# 4. azoth path — the equipment and facility estimators on the extended scope
# ---------------------------------------------------------------------------
def azoth_path():
    """Return (module costs by key, installed delta and new total) from azoth, or None."""
    try:
        import azoth
        import azoth.process as process
    except Exception as exc:                                    # noqa: BLE001
        print(f"azoth not importable ({exc}); using the factored path")
        return None
    q = azoth.ureg.Quantity
    try:
        base = process.equipment_cost_estimate(EQUIPMENT_BASE)
        new = process.equipment_cost_estimate(NEW_EQUIPMENT)
    except Exception as exc:                                    # noqa: BLE001
        print(f"process.equipment_cost_estimate refused ({exc}); using the factored path")
        return None

    def tmc(row):
        return row.total_module_cost / 1e6 if hasattr(row, "total_module_cost") else row[
            "total_module_cost"] / 1e6

    rows_new = list(new.equipment)
    module = {
        "e103": tmc(rows_new[0]),
        "feed_coil": tmc(rows_new[1]),
        "lp_coil": tmc(rows_new[2]),
        "v306": tmc(rows_new[3]),
        "v201_delta": tmc(rows_new[5]) - tmc(rows_new[4]),
    }
    base_rows = [(r.name, r.equipment_type, r.total_module_cost, w)
                 for r, w in zip(base.equipment, WEIGHT_BASE, strict=True)]
    new_rows = [(r.name, r.equipment_type, r.total_module_cost, w)
                for r, w in zip(rows_new, WEIGHT_NEW, strict=True)]
    payload = [{"name": n, "equipment_type": TOPSIDES_TYPE.get(t, "Vessels"),
                "total_module_cost": c, "weight": q(w, "kg")}
               for n, t, c, w in base_rows + new_rows]
    topsides = process.topsides_facility_cost(payload, **TOPSIDES_ARGS)
    installed_new = topsides.project_cost_summary[0].cost / 1e6
    installed_base = process.topsides_facility_cost(
        [{"name": n, "equipment_type": TOPSIDES_TYPE.get(t, "Vessels"),
          "total_module_cost": c, "weight": q(w, "kg")} for n, t, c, w in base_rows],
        **TOPSIDES_ARGS).project_cost_summary[0].cost / 1e6
    return {"module": module, "installed_new_estimate": installed_new,
            "installed_base_check": installed_base}


def factored_path():
    return {"module": dict(FACTORED_MODULE), "installed_new_estimate": None,
            "installed_base_check": None}


def delta_capex(module):
    """Assemble the item table: module cost x the package's installed/module ratio + allowances."""
    items, total = [], 0.0
    for spec in HAZOP_ITEMS:
        mod = sum(module[k] for k in spec["module"])
        installed_mod = mod * INSTALLED_PER_MODULE
        allow = sum(v for _, v in spec["allowances"])
        subtotal = installed_mod + allow
        total += subtotal
        items.append({
            "id": spec["id"], "hazop_rows": spec["rows"], "item": spec["item"],
            "size_basis": spec["size_note"],
            "total_module_musd": round(mod, 4),
            "installed_from_module_musd": round(installed_mod, 3),
            "allowances_musd": [{"what": w, "installed_musd": v} for w, v in spec["allowances"]],
            "delta_installed_musd": round(subtotal, 3),
        })
    return items, total


# ---------------------------------------------------------------------------
# 5. OPEX, levelised cost and the emissions consequence
# ---------------------------------------------------------------------------
def opex_and_levelised(module, delta_installed):
    cf = CRF
    # D2 boiler fuel: 20.49 t/h at 2.14 GJ/t over 0.90 efficiency, at A01's 6 USD/GJ.
    # The reboiler duty is charged on the CO2 entering both absorbers: 20.14 t/h
    # (feed09_basis.json plant.co2_total_t_per_h; equipment_results.json
    # reformer_duty.reboiler_co2_t_per_h carries 20.13 for the same quantity), so
    # 20.14 x 3.0 GJ/t / 2.14 GJ/t = 28.23 t/h — the HAZOP's own 28.2 t/h (hmb amine_duty).
    # Read from the frozen basis, not from a model file: this file must run on the basis alone.
    lp_steam_total_t_h = CO2_TOTAL_T_H * 3.0 / 2.14                                   # 28.23
    steam_gj_per_t = 2.14
    coil_t_h = 4.60 * 3.6 / steam_gj_per_t                                          # 7.74
    boiler_t_h = lp_steam_total_t_h - coil_t_h                                      # 20.49
    boiler_mw_th = boiler_t_h * steam_gj_per_t / 3.6
    boiler_mw_fuel = boiler_mw_th / 0.90
    boiler_gj_y = boiler_mw_fuel * HOURS * 3.6
    lines = [
        {"line": "auxiliary boiler fuel (LP reboiler steam balance)",
         "basis": f"{boiler_t_h:.2f} t/h at {steam_gj_per_t:.2f} GJ/t = {boiler_mw_th:.2f} MW "
                  f"thermal, 0.90 efficiency = {boiler_mw_fuel:.2f} MW NG at 6.0 USD/GJ",
         "value_musd": boiler_gj_y * NG_USD_PER_GJ / 1e6},
        {"line": "maintenance on the added equipment",
         "basis": "4 % of the added total module cost",
         "value_musd": 0.04 * sum(module.values())},
        {"line": "maintenance on the installed allowances",
         "basis": "2 % of the boiler, flare, detection, drum and convection-bank installed cost",
         "value_musd": 0.02 * (2.500 + 2.970 + 4.200 + 0.690 + 0.850)},
        {"line": "insurance and G&A on the added CAPEX",
         "basis": "1.0 % of the delta installed CAPEX",
         "value_musd": 0.010 * delta_installed},
        {"line": "detection package maintenance and calibration",
         "basis": "allowance for 46 detectors and the F&G panel",
         "value_musd": 0.100},
    ]
    delta_opex = sum(line["value_musd"] for line in lines)
    opex_new = BASE_OPEX_MUSD + delta_opex
    h2_t_y = H2_T_H * HOURS
    co2_captured_t_y = CO2_CAPTURED_T_H * HOURS

    before = {
        "capex_musd": BASE_TOTAL_INSTALLED_MUSD,
        "annual_capital_charge_musd": BASE_CAPITAL_CHARGE_MUSD,
        "opex_musd_per_year": BASE_OPEX_MUSD,
        "total_annual_musd": BASE_CAPITAL_CHARGE_MUSD + BASE_OPEX_MUSD,
        "crf": CRF,
        "opex_usd_per_t_h2": BASE_OPEX_MUSD * 1e6 / h2_t_y,
        "levelised_usd_per_t_h2": (BASE_CAPITAL_CHARGE_MUSD + BASE_OPEX_MUSD) * 1e6 / h2_t_y,
        "levelised_usd_per_kg_h2": (BASE_CAPITAL_CHARGE_MUSD + BASE_OPEX_MUSD) * 1e6 / h2_t_y / 1000,
        "opex_usd_per_t_co2": BASE_OPEX_MUSD * 1e6 / co2_captured_t_y,
        "levelised_usd_per_t_co2": (BASE_CAPITAL_CHARGE_MUSD + BASE_OPEX_MUSD) * 1e6 / co2_captured_t_y,
    }
    capex_new = BASE_TOTAL_INSTALLED_MUSD + delta_installed
    cap_new = capex_new * cf
    after = {
        "capex_musd": capex_new,
        "annual_capital_charge_musd": cap_new,
        "opex_musd_per_year": opex_new,
        "total_annual_musd": cap_new + opex_new,
        "crf": CRF,
        "opex_usd_per_t_h2": opex_new * 1e6 / h2_t_y,
        "levelised_usd_per_t_h2": (cap_new + opex_new) * 1e6 / h2_t_y,
        "levelised_usd_per_kg_h2": (cap_new + opex_new) * 1e6 / h2_t_y / 1000,
        "opex_usd_per_t_co2": opex_new * 1e6 / co2_captured_t_y,
        "levelised_usd_per_t_co2": (cap_new + opex_new) * 1e6 / co2_captured_t_y,
    }
    emissions = {
        "boiler_co2_t_per_year": boiler_gj_y * 56.0 / 1000.0,
        "boiler_co2_t_per_h": boiler_gj_y * 56.0 / 1000.0 / HOURS,
        "capture_before": CO2_CAPTURED_T_H / CO2_TOTAL_T_H,
        "capture_after_boiler_vented": CO2_CAPTURED_T_H / (
            CO2_TOTAL_T_H + boiler_gj_y * 56.0 / 1000.0 / HOURS),
        "note": "A33: the boiler flue is vented in this cost case.  Capturing it puts 2.73 t/h "
                "more CO2 into the flue amine, which needs 8.2 GJ/h more reboiler duty, which "
                "needs 2.5 MW more fuel: the loop closes at 16.6 MW of fuel (a 23 % larger "
                "boiler) and holds the 90 % claim.  The amine duty must be re-run to confirm it.",
    }

    # sensitivities, each as a per-tonne move on the levelised cost
    usd_per_t_per_musd = 1e6 / h2_t_y
    fuel_usd_per_musd = HOURS * 3.6 * NG_USD_PER_GJ / 1e6
    co2_t_per_y = boiler_gj_y * 56.0 / 1000.0
    # capturing the boiler's own flue: 3.0 GJ/t CO2 = 0.926 MWh thermal per t CO2, /0.90;
    # each MW of fuel makes 3.6 x 56 / 1000 = 0.2016 t CO2/h, so the loop ratio is 0.1867
    loop_ratio = (3.0 / 3.6 / 0.90) * (3.6 * 56.0 / 1000.0)
    flue_captured_mw = boiler_mw_fuel / (1.0 - loop_ratio)
    boiler_full_mw = (lp_steam_total_t_h * steam_gj_per_t / 3.6) / 0.90
    sensitivities = {
        "boiler flue captured (A33)":
            f"{flue_captured_mw:.2f} MW of fuel instead of {boiler_mw_fuel:.2f} "
            f"({flue_captured_mw / boiler_mw_fuel - 1:.0%} more), OPEX "
            f"+{(flue_captured_mw - boiler_mw_fuel) * fuel_usd_per_musd:.2f} MUSD/y, the 90 % "
            f"claim held: +{(flue_captured_mw - boiler_mw_fuel) * fuel_usd_per_musd * usd_per_t_per_musd:.0f} "
            f"USD/t H2",
        "carbon price on the vented boiler CO2 (21 818 t/y)":
            f"40 USD/t adds {co2_t_per_y * 40 / 1e6:.2f} MUSD/y "
            f"(+{co2_t_per_y * 40 / 1e6 * usd_per_t_per_musd:.0f} USD/t H2); 80 USD/t doubles it",
        "boiler at the full 28.23 t/h (no convection-coil credit)":
            f"{boiler_full_mw:.2f} MW of fuel instead of {boiler_mw_fuel:.2f}, "
            f"+{(boiler_full_mw - boiler_mw_fuel) * fuel_usd_per_musd:.2f} MUSD/y: "
            f"+{(boiler_full_mw - boiler_mw_fuel) * fuel_usd_per_musd * usd_per_t_per_musd:.0f} "
            f"USD/t H2",
        "class-4 band on the delta":
            f"CAPEX {capex_new - 0.30 * delta_installed:.1f}-"
            f"{capex_new + 0.50 * delta_installed:.1f} MUSD, levelised "
            f"{(cap_new + opex_new - 0.30 * delta_installed * CRF) * 1e6 / h2_t_y:.0f}-"
            f"{(cap_new + opex_new + 0.50 * delta_installed * CRF) * 1e6 / h2_t_y:.0f} USD/t H2",
    }
    levelised_block = {
        "convention": "annual capital charge = CRF(8 %, 20 y) = 0.101853 on total installed "
                      "CAPEX, plus the full OPEX; no escalation, no working capital; 8 000 h/y; "
                      "2.0 t/h H2 and 18.124 t/h CO2 captured",
        "before": before, "after": after,
        "delta": {
            "levelised_usd_per_t_h2": after["levelised_usd_per_t_h2"] - before["levelised_usd_per_t_h2"],
            "levelised_usd_per_kg_h2": after["levelised_usd_per_kg_h2"] - before["levelised_usd_per_kg_h2"],
            "levelised_usd_per_t_co2": after["levelised_usd_per_t_co2"] - before["levelised_usd_per_t_co2"],
            "fraction_of_levelised": (after["levelised_usd_per_t_h2"] - before["levelised_usd_per_t_h2"])
            / before["levelised_usd_per_t_h2"],
        },
        "sensitivity": sensitivities,
    }
    return lines, delta_opex, opex_new, levelised_block, emissions


# ---------------------------------------------------------------------------
# 5b. the 111.30 MW re-price, OPEX and levelised cost
# ---------------------------------------------------------------------------
def rebase_111_30(delta_module, delta_installed):
    """Re-price the rev-B cost estimate on the converged 111.30 MW equipment set.

    Method (A37): the installed CAPEX scales as (111.30/100)^0.6 (Turton six-tenths) on the
    gas rate, because every major item - reformer, both amine trains, PSA, CO2 train - is sized
    by the gas it carries. OPEX is re-based line by line by what drives it:
      * natural gas, electricity, amine make-up and CO2 transport scale with the quantity;
      * maintenance and insurance scale with the re-priced CAPEX;
      * catalyst, labour, the flare allowance, the HAZOP delta and the boiler fuel are held at
        their rev-B values (CLOSEOUT O-8 states this convention).
    """
    r = REBASIS
    capex = r["rev_b_capex_musd"] * r["scale_factor"]
    module = (BASE_MODULE_MUSD + delta_module) * r["scale_factor"]
    h2_t_y = r["h2_t_per_h"] * HOURS
    co2_captured_t_y = r["co2_captured_t_per_h"] * HOURS

    gas_musd = r["total_ng_mw"] * HOURS * 3.6 * NG_USD_PER_GJ / 1e6
    elec_musd = r["electricity_mw"] * HOURS * 0.10 / 1e3
    amine_musd = 0.65232 * r["co2_total_t_per_h"] / r["co2_total_priced_t_per_h"]
    ts_musd = 2.1744 * r["co2_captured_t_per_h"] / r["co2_captured_priced_t_per_h"]
    maint_musd = 0.04 * module
    ins_musd = 0.010 * capex
    lines = [
        {"line": "natural gas", "basis": "%.2f MW LHV x %d h at %.1f USD/GJ"
                                         % (r["total_ng_mw"], HOURS, NG_USD_PER_GJ),
         "value_musd": gas_musd},
        {"line": "electricity", "basis": "%.3f MW x %d h at 0.10 USD/kWh"
                                         % (r["electricity_mw"], HOURS),
         "value_musd": elec_musd},
        {"line": "amine make-up", "basis": "1.5 kg/t x %.3f t/h at 3.0 USD/kg"
                                           % r["co2_total_t_per_h"], "value_musd": amine_musd},
        {"line": "CO2 transport and storage", "basis": "15 USD/t x %.3f t/h"
                                                       % r["co2_captured_t_per_h"],
         "value_musd": ts_musd},
        {"line": "catalyst and sorbent", "basis": "held at the rev-B 0.44 (charges, not throughput)",
         "value_musd": 0.44},
        {"line": "maintenance", "basis": "4 %% of the re-priced total module cost (%.3f MUSD)"
                                         % module, "value_musd": maint_musd},
        {"line": "operations labour", "basis": "40 FTE at 60,000 USD/yr (held)", "value_musd": 2.4},
        {"line": "insurance and G&A", "basis": "1.0 % of the re-priced installed CAPEX",
         "value_musd": ins_musd},
        {"line": "flare and consumables allowance", "basis": "held (A12)", "value_musd": 0.5},
        {"line": "auxiliary boiler fuel", "basis": "held at the rev-B 2.338 (O-8)", "value_musd": 2.338},
        {"line": "maintenance on the installed allowances", "basis": "held (O-8)", "value_musd": 0.224},
        {"line": "detection package maintenance and calibration", "basis": "held (O-8)",
         "value_musd": 0.100},
    ]
    opex = sum(line["value_musd"] for line in lines)
    capital = capex * CRF
    total = capital + opex
    levelised = {
        "capex_musd": round(capex, 3),
        "annual_capital_charge_musd": round(capital, 3),
        "opex_musd_per_year": round(opex, 3),
        "total_annual_musd": round(total, 3),
        "crf": CRF,
        "opex_usd_per_t_h2": round(opex * 1e6 / h2_t_y, 1),
        "levelised_usd_per_t_h2": round(total * 1e6 / h2_t_y, 1),
        "levelised_usd_per_kg_h2": round(total * 1e6 / h2_t_y / 1000, 3),
        "opex_usd_per_t_co2": round(opex * 1e6 / co2_captured_t_y, 1),
        "levelised_usd_per_t_co2": round(total * 1e6 / co2_captured_t_y, 1),
    }
    # the two readings the Rev B documents carry, for the record: 4 773 USD/t comes from the
    # priced 360.86 MUSD with its capital charge + the 39.6 MUSD/y OPEX (no CAPEX re-scale), and
    # 39.6 is the rev-B OPEX times the same 1.0663 factor - a six-tenths scaling of the throughput
    # lines, which really scale 1.113
    docs_total = (r["rev_b_capex_musd"] * CRF + r["docs_opex_musd"]) * 1e6
    docs_rescaled_total = (capital + r["docs_opex_musd"]) * 1e6
    cross_check = {
        "docs_capex_plus_docs_opex_usd_per_t_h2": round(docs_total / h2_t_y, 1),
        "rescaled_capex_plus_docs_opex_usd_per_t_h2": round(docs_rescaled_total / h2_t_y, 1),
        "docs_opex_reproduced_musd": round(r["rev_b_opex_musd"] * r["scale_factor"], 3),
        "note": "basis_solve.json quotes opex 39.6 MUSD/y and 4 773 USD/t H2. The 39.6 is the "
                "rev-B 37.156 x 1.0663, i.e. six-tenths applied to the gas, electricity, amine "
                "and T&S lines, which scale with quantity (1.113, 1.055, 1.113, 1.113); the "
                "line-by-line re-base below gives %.3f. The 4 773 uses the priced 360.86 MUSD "
                "CAPEX, not the 385 MUSD re-scale, so it is not the levelised cost of the "
                "111.30 MW plant." % opex,
    }
    return {
        "method": "installed CAPEX = 360.86 x (111.30/100)^0.6 = %.3f MUSD (Turton six-tenths on "
                  "the gas rate, A37); OPEX re-based line by line; levelised = CRF 0.101853 x "
                  "CAPEX + OPEX over %d h/y and 2.0 t/h" % (capex, HOURS),
        "ratio": round(r["ratio"], 6),
        "capacity_exponent": r["capacity_exponent"],
        "scale_factor": round(r["scale_factor"], 6),
        "capex_priced_100mw_musd": r["rev_b_capex_musd"],
        "capex_rescaled_111_30mw_musd": round(capex, 3),
        "capex_class_4_band_musd": [round(capex * 0.70, 1), round(capex * 1.50, 1)],
        "module_rescaled_musd": round(module, 3),
        "opex_lines": lines,
        "opex_musd_per_year": round(opex, 3),
        "levelised": levelised,
        "cross_check": cross_check,
    }


# ---------------------------------------------------------------------------
# 6. main
# ---------------------------------------------------------------------------
def main() -> None:
    # the default path is the record this study's numbers are committed from; `--azoth`
    # re-issues the estimators and rewrites the file with whatever they return
    result = azoth_path() if "--azoth" in sys.argv else None
    path_used = "azoth" if result else "factored"
    if result is None:
        result = factored_path()
        if "--azoth" in sys.argv:
            print("--azoth asked for, but the estimators were unavailable; using the record")

    module = result["module"]
    if result.get("installed_base_check") is not None:
        print(f"baseline check: azoth re-run {result['installed_base_check']:.3f} MUSD against "
              f"the frozen {BASE_TOTAL_INSTALLED_MUSD:.3f}")
    if result.get("installed_new_estimate") is not None:
        delta = result["installed_new_estimate"] - BASE_TOTAL_INSTALLED_MUSD
        print(f"azoth delta by difference: {delta:.3f} MUSD "
              f"(new total {result['installed_new_estimate']:.3f})")

    items, delta_installed = delta_capex(module)
    lines, delta_opex, opex_new, levelised, emissions = opex_and_levelised(module, delta_installed)
    rebasis = rebase_111_30(sum(module.values()), delta_installed)
    rows, duration, critical = forward_pass()
    _, base_duration, base_critical = forward_pass(SCHEDULE_BASE)
    if base_duration != 48 or not set(BASELINE_CRITICAL) <= set(base_critical):
        raise RuntimeError(
            f"the rebuild does not reproduce the frozen plan: {base_duration} weeks and "
            f"zero float {base_critical} against 48 weeks and {BASELINE_CRITICAL}")

    delta_module = sum(module.values())
    results = {
        "case": "AZ-FEED-09",
        "revision": "Rev B — cost and schedule consequences of the independent HAZOP",
        "question": "Q6 rev B — what the 12 basis-invalidating HAZOP actions cost, what they do "
                    "to the schedule, and what the levelised cost becomes",
        "screening": "every cost is AACE Class 4, 2025 USD, CEPCI 810, location factor 1.15, "
                     "band -30/+50 % on the delta; not a quotation",
        "provenance": {
            "path_used": path_used,
            "baseline": "process.equipment_cost_estimate (10 rows) + "
                        "process.topsides_facility_cost (10 rows), rev A, partially_verified",
            "new_items": "process.equipment_cost_estimate (6 rows: E-103, convection feed coil, "
                         "LP steam coil, V-306, V-201 old and new) + "
                         "process.topsides_facility_cost (16 rows)" if path_used == "azoth" else
                         "derived: arithmetic on process.equipment_cost_estimate outputs "
                         "(area^0.6 scaling from the package's waste-heat boiler, weight rate "
                         "for V-306, volume^0.6 for V-201) x the package's installed/module "
                         "ratio 3.4119",
            "v306_size": "Souders-Brown K 0.107 m/s, the package's A-11 basis; process.separator "
                         "is available for the re-run",
            "allowances": "ASSUMPTION A22-A26 (no azoth kind exists for a boiler, a flare "
                          "package, a detector or a rupture disc)",
        },
        "baseline_rev_a": {
            "total_installed_musd": BASE_TOTAL_INSTALLED_MUSD,
            "total_module_musd": BASE_MODULE_MUSD,
            "installed_per_module_ratio": INSTALLED_PER_MODULE,
            "opex_musd_per_year": BASE_OPEX_MUSD,
            "class_4_range_musd": [237.5, 509.0],
        },
        "hazop_delta_capex": {
            "total_module_musd": round(delta_module, 4),
            "total_installed_musd": round(delta_installed, 3),
            "class_4_band_musd": [round(delta_installed * 0.70, 2),
                                  round(delta_installed * 1.50, 2)],
            "items": items,
        },
        "capex_new": {
            "total_installed_musd": round(BASE_TOTAL_INSTALLED_MUSD + delta_installed, 3),
            "delta_musd": round(delta_installed, 3),
            "delta_fraction": delta_installed / BASE_TOTAL_INSTALLED_MUSD,
            "class_4_band_musd": [round((BASE_TOTAL_INSTALLED_MUSD + delta_installed) * 0.70, 1),
                                  round((BASE_TOTAL_INSTALLED_MUSD + delta_installed) * 1.50, 1)],
            "note": "the reformer is still priced as a reactor, not a fired furnace, so this "
                    "remains a floor (rev A R10); the delta does not repair that.  The delta is "
                    "6.4 % of the installed CAPEX and covers 10 of the 59 HAZOP rows; the other "
                    "49 carry a calculation, a vendor guarantee or scope owned by another group "
                    "(K-100 inlet compressor, gas analysers, ESD/valve packages, burner "
                    "management, V-101/A-101 relief).",
        },
        "opex_new": {
            "delta_lines": lines,
            "delta_musd_per_year": delta_opex,
            "total_musd_per_year": opex_new,
        },
        "levelised": levelised,
        "rebasis_111_30_mw": rebasis,
        "emissions_consequence": emissions,
        "schedule": {
            "baseline_weeks": 48,
            "new_duration_weeks": duration,
            "delta_weeks": duration - 48,
            "zero_float_activities": critical,
            "baseline_critical_path": " -> ".join(BASELINE_CRITICAL),
            "baseline_reproduction": {
                "duration_weeks": base_duration,
                "zero_float_activities": base_critical,
                "verdict": "the same lags on the frozen 20-activity set reproduce 48 weeks and "
                           "the frozen critical path is inside the zero-float set, so the delta "
                           "is the new items alone",
            },
            "activities": rows,
            "note": "A36: the lags reproduce the frozen 48-week plan exactly; the new items add "
                    "the convection-bank delivery (A22) and the E-103 fabrication (A21) to the "
                    "long-lead set and extend detailed engineering (A06) and the HAZOP close-out "
                    "(A07)",
        },
        "assumptions": ASSUMPTIONS_NEW,
    }
    out = HERE / "field_results.json"
    previous = json.loads(out.read_text()) if out.exists() else {}
    merged = dict(previous)               # the rev-A blocks stay in place, cited as before
    merged.update(results)                # the rev-B blocks are added beside them
    by_id = {a["id"]: a for a in previous.get("assumptions", [])}
    for assumption in ASSUMPTIONS_NEW:    # keyed, so a re-run does not duplicate A18-A36
        by_id[assumption["id"]] = assumption
    merged["assumptions"] = list(by_id.values())
    if "--write" in sys.argv:
        out.write_text(json.dumps(merged, indent=2) + "\n")
        print(f"wrote {out}")
    else:
        print(f"{out.name} not rewritten: pass --write to regenerate it from the default path")

    capex_new = BASE_TOTAL_INSTALLED_MUSD + delta_installed
    print(f"path                  {path_used}")
    print(f"delta CAPEX           {delta_installed:.2f} MUSD")
    print(f"total installed CAPEX {capex_new:.2f} MUSD  (was "
          f"{BASE_TOTAL_INSTALLED_MUSD:.2f})")
    print(f"OPEX                  {levelised['before']['opex_musd_per_year']:.2f} -> "
          f"{levelised['after']['opex_musd_per_year']:.2f} MUSD/y")
    print(f"levelised             {levelised['before']['levelised_usd_per_t_h2']:.0f} -> "
          f"{levelised['after']['levelised_usd_per_t_h2']:.0f} USD/t H2")
    print(f"per t CO2 captured    {levelised['before']['levelised_usd_per_t_co2']:.0f} -> "
          f"{levelised['after']['levelised_usd_per_t_co2']:.0f} USD/t")
    print(f"schedule              {duration} weeks (baseline check {base_duration}), zero float: "
          f"{', '.join(critical)}")
    rb = rebasis
    print("--- re-priced on the converged 111.30 MW basis (model/basis_solve.json) ---")
    print(f"method                installed CAPEX = 360.86 x (111.30/100)^{rb['capacity_exponent']}"
          f" = {rb['capex_rescaled_111_30mw_musd']:.2f} MUSD")
    print(f"CAPEX                 {rb['capex_priced_100mw_musd']:.2f} -> "
          f"{rb['capex_rescaled_111_30mw_musd']:.2f} MUSD  "
          f"(class 4: {rb['capex_class_4_band_musd'][0]:.1f}-{rb['capex_class_4_band_musd'][1]:.1f})")
    print(f"OPEX                  {rb['opex_musd_per_year']:.2f} MUSD/y "
          f"(docs quote {REBASIS['docs_opex_musd']:.1f}; six-tenths of the rev-B 37.156 = "
          f"{rb['cross_check']['docs_opex_reproduced_musd']:.2f})")
    print(f"levelised             {rb['levelised']['levelised_usd_per_t_h2']:.0f} USD/t H2 "
          f"({rb['levelised']['levelised_usd_per_kg_h2']:.2f} USD/kg), "
          f"{rb['levelised']['levelised_usd_per_t_co2']:.0f} USD/t CO2 captured")
    print(f"docs cross-check      {rb['cross_check']['docs_capex_plus_docs_opex_usd_per_t_h2']:.0f} "
          f"USD/t H2 on the priced CAPEX + the 39.6 OPEX; "
          f"{rb['cross_check']['rescaled_capex_plus_docs_opex_usd_per_t_h2']:.0f} on the re-scale")

    # reproduction check against the committed record
    committed = [
        ("delta CAPEX", delta_installed,
         previous.get("hazop_delta_capex", {}).get("total_installed_musd")),
        ("total installed CAPEX", capex_new, previous.get("capex_new", {}).get("total_installed_musd")),
        ("levelised before, USD/t H2",
         levelised["before"]["levelised_usd_per_t_h2"],
         previous.get("levelised", {}).get("before", {}).get("levelised_usd_per_t_h2")),
        ("levelised after, USD/t H2",
         levelised["after"]["levelised_usd_per_t_h2"],
         previous.get("levelised", {}).get("after", {}).get("levelised_usd_per_t_h2")),
        ("schedule, weeks", duration, previous.get("schedule", {}).get("new_duration_weeks")),
    ]
    print("--- against the committed field_results.json ---")
    for label, got, want in committed:
        if want is None:
            print(f"{label:28s} {got:10.2f}   (no committed value)")
        else:
            verdict = "match" if abs(float(got) - float(want)) <= 0.05 else "DIFFERS"
            print(f"{label:28s} {got:10.2f}   committed {float(want):10.2f}   {verdict}")


if __name__ == "__main__":
    main()
