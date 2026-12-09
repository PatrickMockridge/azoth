#!/usr/bin/env python3
"""AZ-FEED-09 Q3 REV C -- process equipment, CO2 train, reformer duty and utilities.

Rev C re-bases the whole table on the converged 111.30 MW basis of model/basis_solve.json:
the reformer feed is 386.58 mol/s (2.000 t/h at PSA 0.90), the fuel NG 35.265 MW (2.612 t/h),
the CO2 produced 22.41 t/h (10.39 of it through the flue amine, 20.17 captured), the fired duty
55.20 MW, the amine reboilers 18.68 MW and the CO2 train 1.79 MW. Every calc id is unchanged;
only the inputs and the sizes that scale with throughput moved, and the energy margin is
recomputed at the converged basis (it prints 0.00: demand 58.871 MW = budget 58.872 MW).

Rev B implemented the independent HAZOP findings that belong to the process group:

  HAZ-13  E-103 feed/effluent exchanger + the convection-section preheat coils are now in the
          equipment table AND in the balance; the fired duty is derived from the island heat
          balance (eta 0.90), and the closure is stated with its residual.
  HAZ-53  the LP reboiler steam has a source: a convection-section coil (E-107, 28.2 t/h at
          2.5 bara) with the flue-gas check that says how much of it the flue heat holds.
  HAZ-21  the condensate flow is 8.722 t/h (the rev A JSON carried 2.4222 t/h: a kg/s label).
  C2      K-101 interstage 46.915 bara (was 45.8).
  C3/I2   ONE CO2 compression value, 1.794 MW at the converged flow (azoth x4). 1.815 and 3.50
          withdrawn; 1.611 was the same train at the 100 MW flow.

Every number is either
  * a recorded azoth_calc result (dict AZOTH below, with calc id, provenance, warnings, and the
    exact inputs in the units azoth_spec asked for), or
  * a hand-basis calculation shown in full and labelled ASSUMPTION with its formula and inputs.

Frozen inputs are read from model/feed09_basis.json (nb09 PR #149) -- cited, not re-derived.

azoth ids used, and what they are:
  process.heater          NeqSim Heater (PR cubic), isobaric enthalpy step          partially_verified
  process.heat_exchanger  NeqSim HeatExchanger, pinned outlet                     partially_verified
  process.compressor      NeqSim Compressor, no-chart isentropic branch (PR cubic)  partially_verified
  eos.co2_srk_density     SRK density of pure CO2                                  partially_verified
  eos.water_phase         IAPWS-IF97 water/steam state                              partially_verified
  hydraulics.pump_power   NeqSim Pump.run, rho*g*q*H/eta                           partially_verified

The island heat balance is a cp / steam-table screening balance (A-24, A-26); the azoth ids that
can replace each coefficient are called in process_hmb.py's azoth_crosscheck() block.

Run:  python process_equipment.py          (writes equipment_results.json beside this file)
"""

from __future__ import annotations

import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
BASIS = os.path.join(HERE, "feed09_basis.json")
OUT = os.path.join(HERE, "equipment_results.json")

# ---------------------------------------------------------------------------------------------
# Frozen basis (read, never re-derived)
# ---------------------------------------------------------------------------------------------
with open(BASIS, "r", encoding="utf-8") as fh:
    BASIS_D = json.load(fh)

# ---------------------------------------------------------------------------------------------
# The converged 111.30 MW basis (model/basis_solve.json). feed09_basis.json stays the frozen
# 100 MW record and is still read for the items the re-basing does not move; the scaling
# quantities below are the Rev B solve's own numbers and are cited, not re-derived.
# ---------------------------------------------------------------------------------------------
FEED_BASE = 381.32                     # mol/s, the rev-B basis run
FEED_N = 386.58                        # mol/s, 2.000 t/h at PSA 0.90 (basis_solve.json)
SCALE = FEED_N / FEED_BASE             # 1.013794
PROD_N = 540.0833                      # mol/s, SMR outlet (process.gibbs_reactor, this run)
TOTAL_NG_MW = 111.30                   # MW LHV total natural gas (converged root)
PROCESS_NG_MW = 75.0 * SCALE           # 76.035 MW, 5.632 t/h reformer feed
FUEL_NG_MW = TOTAL_NG_MW - PROCESS_NG_MW   # 35.265 MW, 2.612 t/h external fuel
TAIL_GAS_LHV_MW = 23.606               # process_hmb tail flows x LHV (H2 30.62 + CH4 19.89 + CO 0.83)
AMINE_CO2_T_PER_H = 22.414             # CO2 entering both absorbers (process_hmb co2.total_t_per_h)
AMINE_FLUE_CO2_T_PER_H = 10.386        # the flue share of it
AMINE_SYNGAS_CO2_T_PER_H = 12.029      # the syngas share (process.gibbs_reactor, LTS)
CO2_CAPTURED_T_PER_H = 20.173          # 90 % of the produced total
CO2_COMPRESSION_MW = 1.794             # process.compressor x4 at 127.345 mol/s (sum 1.7939)
H2_COMPRESSION_MW = 0.882              # 0.870 x SCALE (core_h2_results 0.852)

NG_LHV_MW = TOTAL_NG_MW                                      # 111.30 MW
FUEL_SHARE_MW = FUEL_NG_MW                                   # 35.265 MW
NG_LHV_MJ_PER_KG = 48.6                                          # nb09 s3, A01
SMR_OUT = BASIS_D["smr"]["outlet_mol_per_s"]
LTS_OUT = BASIS_D["wgs"]["lts_out_mol_per_s"]
CAP = BASIS_D["capture"]
CO2EXP = BASIS_D["co2_export"]
PSA = BASIS_D["psa"]
H2EXP = BASIS_D["h2_export"]

# ---------------------------------------------------------------------------------------------
# Recorded azoth_calc results. Inputs are exactly what was passed, in azoth's units
# (Pa, K, mol/s, m**3/s, kg/m**3, m).
# ---------------------------------------------------------------------------------------------
AZOTH = {
    "heater_products_1bar": {
        "calc_id": "process.heater",
        "verification": "partially_verified",
        "warnings": [],
        "backend": "rust",
        "provenance": "spec 515b9f7d58a1, rust 294fc32ec8c6",
        "inputs": {
            "components": ["methane", "water", "CO", "CO2", "hydrogen"],
            "inlet_n": {"value": 532.692, "unit": "mol/s"},
            "inlet_p": {"value": 100000, "unit": "Pa"},
            "inlet_t": {"value": 400.0, "unit": "K"},
            "inlet_z": [0.0368337, 0.340749, 0.0881351, 0.0539749, 0.4803073],
            "outlet_temperature": {"value": 1123.15, "unit": "K"},
        },
        "outputs": {
            "outlet_duty": {"value": 13453545.400157165, "unit": "W"},
            "outlet_h": {"value": 29234.232976890304, "unit": "J/mol"},
            "outlet_t": {"value": 1123.15, "unit": "K"},
        },
        "note": "product-mixture sensible heat, 400 -> 1123.15 K at 1 bar, all components vapour "
                "(no condensation path, so no latent heat is smuggled into the balance)",
    },
    "heater_products_25bar_rejected": {
        "calc_id": "process.heater",
        "verification": "partially_verified",
        "warnings": [],
        "backend": "rust",
        "provenance": "spec 515b9f7d58a1, rust 294fc32ec8c6",
        "inputs": {
            "components": ["methane", "water", "CO", "CO2", "hydrogen"],
            "inlet_n": {"value": 532.692, "unit": "mol/s"},
            "inlet_p": {"value": 2500000, "unit": "Pa"},
            "inlet_t": {"value": 298.15, "unit": "K"},
            "inlet_z": [0.0368337, 0.340749, 0.0881351, 0.0539749, 0.4803073],
            "outlet_temperature": {"value": 1123.15, "unit": "K"},
        },
        "outputs": {
            "outlet_duty": {"value": 23453475.19616819, "unit": "W"},
            "outlet_h": {"value": 29222.30331634719, "unit": "J/mol"},
        },
        "note": "REJECTED as the reformer sensible term: at 25 bar and 298.15 K the mixture carries "
                "181.5 mol/s of liquid water, so this duty includes ~8.0 MW of latent heat that the "
                "gaseous formation-enthalpy reference below does not. Kept as a diagnostic only.",
    },
    "flue_1273_423": {
        "calc_id": "process.heater",
        "verification": "partially_verified",
        "warnings": [],
        "backend": "rust",
        "provenance": "spec 515b9f7d58a1, rust 294fc32ec8c6",
        "inputs": {
            "components": ["nitrogen", "oxygen", "CO2", "water"],
            "inlet_n": {"value": 707.4, "unit": "mol/s"},
            "inlet_z": [0.7139, 0.0243, 0.0738, 0.188],
            "inlet_p": {"value": 105000, "unit": "Pa"},
            "inlet_t": {"value": 1273.15, "unit": "K"},
            "outlet_temperature": {"value": 423.15, "unit": "K"},
        },
        "outputs": {"outlet_duty": {"value": -20919061.672778167, "unit": "W"}},
        "note": "HAZ-13/HAZ-53: the heat the wet flue releases between a 1000 C convection-section "
                "inlet and a 150 C stack, at the 48.286 MW gross fired duty. This is the ceiling on "
                "what the convection section can absorb without raising the stack temperature.",
    },
    "co2_stage_1": {
        "calc_id": "process.compressor",
        "verification": "partially_verified",
        "warnings": ["RANGE_CHECK_SKIPPED", "RANGE_CHECK_SKIPPED"],
        "backend": "rust",
        "provenance": "spec 1eef6f32c587, rust d4fe02c374d4",
        "inputs": {
            "components": ["CO2"], "inlet_n": {"value": 127.345, "unit": "mol/s"},
            "inlet_p": {"value": 190000, "unit": "Pa"}, "inlet_t": {"value": 318.15, "unit": "K"},
            "inlet_z": [1.0], "outlet_pressure": {"value": 525000, "unit": "Pa"},
            "isentropic_efficiency": 0.78,
        },
        "outputs": {
            "power": {"value": 485716.1156267958, "unit": "W"},
            "outlet_t": {"value": 414.84288813783974, "unit": "K"},
            "outlet_p": {"value": 525000.0, "unit": "Pa"},
        },
    },
    "co2_stage_2": {
        "calc_id": "process.compressor",
        "verification": "partially_verified",
        "warnings": ["RANGE_CHECK_SKIPPED", "RANGE_CHECK_SKIPPED"],
        "backend": "rust",
        "provenance": "spec 1eef6f32c587, rust d4fe02c374d4",
        "inputs": {
            "components": ["CO2"], "inlet_n": {"value": 127.345, "unit": "mol/s"},
            "inlet_p": {"value": 525000, "unit": "Pa"}, "inlet_t": {"value": 313.15, "unit": "K"},
            "inlet_z": [1.0], "outlet_pressure": {"value": 1450000, "unit": "Pa"},
            "isentropic_efficiency": 0.78,
        },
        "outputs": {
            "power": {"value": 470002.505514482, "unit": "W"},
            "outlet_t": {"value": 409.65658343789806, "unit": "K"},
            "outlet_p": {"value": 1450000.0, "unit": "Pa"},
        },
    },
    "co2_stage_3": {
        "calc_id": "process.compressor",
        "verification": "partially_verified",
        "warnings": ["RANGE_CHECK_SKIPPED", "RANGE_CHECK_SKIPPED"],
        "backend": "rust",
        "provenance": "spec 1eef6f32c587, rust d4fe02c374d4",
        "inputs": {
            "components": ["CO2"], "inlet_n": {"value": 127.345, "unit": "mol/s"},
            "inlet_p": {"value": 1450000, "unit": "Pa"}, "inlet_t": {"value": 313.15, "unit": "K"},
            "inlet_z": [1.0], "outlet_pressure": {"value": 4010000, "unit": "Pa"},
            "isentropic_efficiency": 0.78,
        },
        "outputs": {
            "power": {"value": 448913.99527069833, "unit": "W"},
            "outlet_t": {"value": 411.7128980155255, "unit": "K"},
            "outlet_p": {"value": 4010000.0, "unit": "Pa"},
        },
    },
    "co2_stage_4": {
        "calc_id": "process.compressor",
        "verification": "partially_verified",
        "warnings": ["RANGE_CHECK_SKIPPED", "RANGE_CHECK_SKIPPED"],
        "backend": "rust",
        "provenance": "spec 1eef6f32c587, rust d4fe02c374d4",
        "inputs": {
            "components": ["CO2"], "inlet_n": {"value": 127.345, "unit": "mol/s"},
            "inlet_p": {"value": 4010000, "unit": "Pa"}, "inlet_t": {"value": 313.15, "unit": "K"},
            "inlet_z": [1.0], "outlet_pressure": {"value": 11100000, "unit": "Pa"},
            "isentropic_efficiency": 0.78,
        },
        "outputs": {
            "power": {"value": 389299.3113668594, "unit": "W"},
            "outlet_t": {"value": 413.71224241644745, "unit": "K"},
            "outlet_p": {"value": 11100000.0, "unit": "Pa"},
        },
    },
    "co2_dense_state": {
        "calc_id": "eos.co2_srk_density",
        "verification": "partially_verified",
        "warnings": [],
        "backend": "rust",
        "provenance": "spec 63df4fb58572, rust e7183640ec01",
        "inputs": {"P": {"value": 11100000, "unit": "Pa"}, "T": {"value": 293.15, "unit": "K"}},
        "outputs": {
            "density_kg_per_m3": {"value": 806.3644311914485, "unit": "kg/m**3"},
            "z_factor": {"value": 0.26370702104775257, "unit": "dimensionless"},
            "molar_volume": {"value": 5.457830020475081e-05, "unit": "m**3/mol"},
        },
    },
    "p101_amine_circulation": {
        "calc_id": "hydraulics.pump_power",
        "verification": "partially_verified",
        "warnings": [],
        "backend": "rust",
        "provenance": "spec 34fb8ea3c5c7, rust fbd0ee2cda14",
        "inputs": {
            "rho": {"value": 1020.0, "unit": "kg/m**3"},
            "q": {"value": 0.0694, "unit": "m**3/s"},
            "H": {"value": 90.0, "unit": "m"},
            "eta": {"value": 0.75, "unit": "dimensionless"},
        },
        "outputs": {"power": {"value": 83303.17682400001, "unit": "W"}},
        "note": "the azoth id carries the physics; 250 m3/h x 90 m is the ASSUMPTION (A-17)",
    },
}

# The azoth calls the island balance can be re-derived with, as soon as the bridge is available.
# Recorded here with their inputs so the run is reproducible and the estimate is not silent.
AZOTH_PENDING = [
    {"block": "e103", "calc_id": "process.heat_exchanger",
     "inputs": {"hot_components": ["methane", "water", "CO", "CO2", "hydrogen"],
                "hot_in_n": 540.08328,
                "hot_in_z": [0.03683388, 0.34074805, 0.08813566, 0.05397508, 0.48030733],
                "hot_in_p": 2500000, "hot_in_t": 1123.15,
                "cold_components": ["methane", "water"], "cold_in_n": 386.58,
                "cold_in_z": [0.25, 0.75], "cold_in_p": 2500000, "cold_in_t": 500.0,
                "hot_outlet_temperature": 923.15, "flow_arrangement": "counterflow"},
     "status": "called by model/process_hmb.py azoth_crosscheck(); the reviewed E-103 value in this "
               "file is the process.heater duty at the same flow (4.0240 MW)"},
    {"block": "e101", "calc_id": "process.heater",
     "inputs": {"components": ["methane", "water", "CO", "CO2", "hydrogen"], "inlet_n": 540.08328,
                "inlet_z": [0.03683388, 0.34074805, 0.08813566, 0.05397508, 0.48030733],
                "inlet_p": 2500000, "inlet_t": 923.15, "outlet_temperature": 623.15},
     "status": "called by model/process_hmb.py azoth_crosscheck(); 5.6999 MW"},
    {"block": "steam states", "calc_id": "eos.water_phase",
     "inputs": {"25 bara sat vapour": {"P": 2500000, "T": 497.2},
                "BFW 105 C": {"P": 2500000, "T": 378.15},
                "2.5 bara sat vapour": {"P": 250000, "T": 401.0},
                "2.5 bara sat liquid": {"P": 250000, "T": 400.0}},
     "status": "called by model/process_hmb.py azoth_crosscheck(); A-26 quotes the IF97 values it "
               "ports (2802.3 / 440.2 / 2716.4 / 535.4 kJ/kg)"},
]

FAILED_ATTEMPTS = [
    {
        "calc_id": "process.gas_scrubber",
        "attempts": 2,
        "symptom": "input refused: 'The calculation refused an input. Check azoth_spec for its unit, "
                   "type and valid range. (input: inputs)'",
        "evidence": "plan trips T1 at calcSeq 9 (with orientation/safety_factor/max_operation_pressure/"
                    "mechanical_design) and calcSeq 10 (feed inputs only: components, feed_n, feed_p, "
                    "feed_t, feed_z)",
        "diagnosis": "the feed record accepted by process.gas_scrubber in this checkout is not the "
                     "five-field one this script passes; two refusals on the same signature mean the "
                     "formulation, not the symptom, is wrong -- not retried",
        "consequence": "no vessel is sized by an azoth id; V-101/V-102 use the Souders-Brown hand "
                       "basis below, labelled ASSUMPTION (A-11)",
    }
]

# ---------------------------------------------------------------------------------------------
# Rev B heat-integration constants (ASSUMPTION; each cited in the JSON row that uses it)
# ---------------------------------------------------------------------------------------------
CP_FEED = 35.5                 # J/mol/K, mean 298-823 K                       A-24
CP_PROD = 34.4                 # J/mol/K, mean 1123-623 K                      A-24
CP_FLUE = 30.6                 # J/mol/K near the stack                        A-24
H_STEAM_25 = 2802.3            # kJ/kg, saturated vapour 25 bara (IF97)        A-26
H_BFW = 440.2                  # kJ/kg, BFW 105 C                              A-26
H_STEAM_2P5 = 2716.4           # kJ/kg, saturated vapour 2.5 bara (IF97)       A-26
H_COND_2P5 = 535.4             # kJ/kg, saturated liquid 2.5 bara, hfg 2181    A-26
TUBE_INLET_K = 823.15          # 550 C reformer tube inlet, rev B
MIXER_OUT_K = 500.0            # adiabatic NG + 25 bara 300 C steam mix        A-27
E103_HOT_OUT_K = 923.15        # 650 C effluent leaving E-103
ETA_FIRED = 0.90               # rev B fired efficiency                        A-28
FLUE_HEAT_1273_423_MW = 20.919  # AZOTH["flue_1273_423"], at 48.286 MW fuel (the reference)
FLUE_REF_FUEL_MW = 48.286      # the fired duty the flue-heat value belongs to
PROCESS_DUTY_MW = 29.578 * SCALE   # reformer process duty at 386.58 mol/s (29.986 MW)
E103_AZOTH_MW = 4.0240         # process.heater, 540.0833 mol/s, 1123.15 -> 923.15 K
E101_AZOTH_MW = 5.6999         # process.heater, 540.0833 mol/s, 923.15 -> 623.15 K
REACTION_STEAM_MW = 12.170 * SCALE   # 18.80 t/h x (2802.3-440.2) kJ/kg = 12.338 MW
REACTION_STEAM_T_PER_H = 18.55 * SCALE
LP_COIL_BASE_MW = 17.831       # 28.2 t/h sizing coil at the 100 MW rate
LP_STEAM_T_PER_H = 28.2 * (TOTAL_NG_MW / 100.0)   # 31.39 t/h at 111.30 MW
AMINE_GJ_PER_T = 3.0
# AMINE_CO2_T_PER_H (22.414), CO2_COMPRESSION_MW (1.794), H2_COMPRESSION_MW (0.882) and
# BOP_MW (1.000) are set in the basis block at the top of the file.
BOP_MW = 1.000

HF_GAS_KJ_PER_MOL = {          # standard enthalpy of formation, gas, 298.15 K (NIST/Perry)
    "methane": -74.873, "water": -241.826, "CO": -110.527, "CO2": -393.522, "hydrogen": 0.0,
}
LHV_KJ_PER_MOL = {"hydrogen": 241.8, "methane": 802.3, "CO": 283.0, "CO2": 0.0, "water": 0.0}
CP_298_400 = {                 # mean cp, 298.15-400 K, J/(mol K) (ideal-gas, Perry/NIST)
    "methane": 35.7, "water": 33.6, "CO": 29.2, "CO2": 37.4, "hydrogen": 28.9,
}
R_GAS = 8.314                  # J/(mol K)

CO2_MOL = 20173.0 / 3600.0 / 0.04401      # 127.34 mol/s captured CO2 at 20.17 t/h
STAGES_P = [1.9e5, 5.25e5, 14.5e5, 40.1e5, 111.0e5]   # ratios (111/1.9)^(1/4) = 2.765


def mw_of(x):
    """Molar mass from the basis composition, kg/mol."""
    return {"methane": 0.016043, "ethane": 0.030070, "propane": 0.044097,
            "n-butane": 0.058124, "CO2": 0.044010, "nitrogen": 0.028013}.get(x, 0.0)


# ---------------------------------------------------------------------------------------------
# 1. Reformer island, fired duty and the closure (HAZ-13, HAZ-53)
# ---------------------------------------------------------------------------------------------
def reformer_island():
    """R-101 + E-103 + E-101 + the convection section, and the fired duty it implies.

    Re-based on the 111.30 MW basis: the process duty scales with the feed (29.986 MW at
    386.58 mol/s), E-103 and E-101 are the azoth process.heater results at 540.0833 mol/s, the
    reaction steam scales with the feed (12.338 MW) and the LP coil is the 28.2 t/h sizing case
    scaled with the total gas rate (31.39 t/h, 19.846 MW), as basis_solve.py's closure does.
    """
    c_feed = FEED_N * CP_FEED / 1000.0                    # kW/K
    c_prod = PROD_N * CP_PROD / 1000.0                    # kW/K

    s_feed_298_823 = c_feed * (TUBE_INLET_K - 298.15) / 1000.0
    q_rad = PROCESS_DUTY_MW - s_feed_298_823

    q_e103 = E103_AZOTH_MW
    feed_out_k = MIXER_OUT_K + q_e103 / c_feed * 1000.0
    q_e101 = E101_AZOTH_MW
    steam_e101_t_h = q_e101 / ((H_STEAM_25 - H_BFW) / 1000.0) * 3.6
    q_conv_steam = REACTION_STEAM_MW - q_e101
    steam_conv_t_h = q_conv_steam / ((H_STEAM_25 - H_BFW) / 1000.0) * 3.6
    q_conv_feed = c_feed * (TUBE_INLET_K - feed_out_k) / 1000.0

    q_lp = LP_COIL_BASE_MW * (TOTAL_NG_MW / 100.0)
    q_lp_at_3 = AMINE_CO2_T_PER_H * AMINE_GJ_PER_T / 3.6
    lp_coil_demand = q_lp_at_3 * (H_STEAM_2P5 - H_BFW) / (H_STEAM_2P5 - H_COND_2P5)
    lp_steam_exact = q_lp_at_3 / ((H_STEAM_2P5 - H_COND_2P5) / 1000.0) * 3.6

    q_abs = q_rad + q_conv_feed + q_conv_steam + q_lp
    q_fuel = q_abs / ETA_FIRED
    q_effluent = q_e103 + q_e101
    flue_avail = FLUE_HEAT_1273_423_MW * q_fuel / FLUE_REF_FUEL_MW
    conv_demand = q_conv_feed + q_conv_steam + q_lp

    consumers = {
        "reformer furnace (incl. LP steam coil)": q_fuel,
        "amine reboilers - served by the E-107 LP coil inside the furnace duty above": 0.0,
        "H2 compression (electric)": H2_COMPRESSION_MW,
        "CO2 compression (electric, azoth)": CO2_COMPRESSION_MW,
        "BFW / pumps / BOP (electric)": BOP_MW,
    }
    total = sum(consumers.values())
    fuel_available = FUEL_SHARE_MW + TAIL_GAS_LHV_MW
    lp_coil_short = conv_demand - flue_avail

    closures = {}
    for gj in (2.5, 3.0, 4.0):
        reboiler = AMINE_CO2_T_PER_H * gj / 3.6
        coil = LP_COIL_BASE_MW * (gj / 3.0) * (TOTAL_NG_MW / 100.0)
        q_abs_gj = q_rad + q_conv_feed + q_conv_steam + coil
        fuel_gj = q_abs_gj / ETA_FIRED
        tot = fuel_gj + H2_COMPRESSION_MW + CO2_COMPRESSION_MW + BOP_MW
        closures[str(gj)] = {"coil_mw": round(coil, 3),
                             "reboiler_mw": round(reboiler, 3),
                             "fired_duty_mw": round(fuel_gj, 3),
                             "total_demand_mw": round(tot, 3),
                             "margin_mw": round(fuel_available - tot, 3)}

    return {
        "process_duty_mw": round(PROCESS_DUTY_MW, 3),
        "feed_sensible_298_823_mw": round(s_feed_298_823, 3),
        "radiant_duty_mw": round(q_rad, 3),
        "e103_duty_mw": round(q_e103, 3),
        "e103_feed_out_k": round(feed_out_k, 2),
        "e103_approach_k": round(E103_HOT_OUT_K - feed_out_k, 1),
        "e101_duty_mw": round(q_e101, 3),
        "e101_steam_t_per_h": round(steam_e101_t_h, 2),
        "convection_steam_coil_mw": round(q_conv_steam, 3),
        "convection_steam_coil_t_per_h": round(steam_conv_t_h, 2),
        "convection_feed_coil_mw": round(q_conv_feed, 3),
        "lp_coil_mw": round(q_lp, 3),
        "lp_steam_t_per_h": round(LP_STEAM_T_PER_H, 2),
        "lp_steam_exact_t_per_h": round(lp_steam_exact, 2),
        "lp_steam_exact_mw": round(q_lp_at_3, 3),
        "lp_coil_demand_mw": round(lp_coil_demand, 3),
        "effluent_recovered_mw": round(q_effluent, 3),
        "furnace_absorbed_mw": round(q_abs, 3),
        "fired_efficiency": ETA_FIRED,
        "fired_duty_mw": round(q_fuel, 3),
        "fired_duty_excl_lp_coil_mw": round((q_rad + q_conv_feed + q_conv_steam) / ETA_FIRED, 3),
        "flue_heat_1273_423_mw": round(flue_avail, 3),
        "convection_demand_mw": round(conv_demand, 3),
        "lp_coil_shortfall_mw": round(lp_coil_short, 3),
        "fuel_available_mw": round(fuel_available, 3),
        "tail_gas_lhv_credit_mw": TAIL_GAS_LHV_MW,
        "ng_to_reformer_mw": round(q_fuel - TAIL_GAS_LHV_MW, 3),
        "ng_to_reformer_t_per_h": round((q_fuel - TAIL_GAS_LHV_MW) * 3.6 / NG_LHV_MJ_PER_KG, 3),
        "ng_left_for_utilities_mw": round(FUEL_SHARE_MW - (q_fuel - TAIL_GAS_LHV_MW), 3),
        "consumers_mw": {k: round(v, 3) for k, v in consumers.items()},
        "consumers_total_mw": round(total, 3),
        "margin_mw": null_round(fuel_available - total),
        "margin_unrounded_mw": round(fuel_available - total, 6),
        "reformer_plus_reboiler_mw": round(q_fuel, 3),
        "reformer_plus_reboiler_over_budget_mw": round(q_fuel - fuel_available, 3),
        "closure_by_amine_duty": closures,
        "basis_change": {
            "total_ng_mw": TOTAL_NG_MW,
            "process_ng_mw": round(PROCESS_NG_MW, 3),
            "fuel_ng_mw": round(FUEL_NG_MW, 3),
            "statement": "the basis is the converged root of basis_solve.json: %.2f MW total NG "
                         "(%.3f process + %.3f fuel), demand = budget = %.3f MW, fired %.3f MW. "
                         "Held at 100 MW the same model makes 1.795 t/h, not 2.0."
                         % (TOTAL_NG_MW, PROCESS_NG_MW, FUEL_NG_MW, total, q_fuel),
        },
        "reaction_steam_t_per_h": round(REACTION_STEAM_T_PER_H, 2),
    }


def null_round(x, nd=3):
    """Round for reporting, but never print a signed zero: a residual inside the last digit
    of the reporting precision is a converged balance, not a margin."""
    return 0.0 if abs(x) < 0.5 * 10 ** -nd else round(x, nd)


def steam_and_utilities():
    rxn_steam_kg_s = FEED_N * 0.75 * 0.018015             # 18.80 t/h at S/C 3.0
    e101_mw = E101_AZOTH_MW                                # azoth process.heater, 923.15 -> 623.15 K
    e101_kg_s = e101_mw / ((H_STEAM_25 - H_BFW) / 1000.0)
    steam_conv_kg_s = rxn_steam_kg_s - e101_kg_s
    reboiler_mw = AMINE_CO2_T_PER_H * AMINE_GJ_PER_T * 1000.0 / 3600.0
    coil_mw = LP_COIL_BASE_MW * (TOTAL_NG_MW / 100.0)      # the sizing coil the island carries
    lp_steam_kg_s = reboiler_mw / ((H_STEAM_2P5 - H_COND_2P5) / 1000.0)

    # E-102: shifted gas 540.0833 mol/s, 473.15 -> 313.15 K, condensing the water to 40 C
    n_gas = PROD_N
    dh_gas = n_gas * 33.0 * (473.15 - 313.15) / 1e6            # MW, cp_avg 33 J/mol/K
    dh_cond = LTS_OUT["water"] * SCALE * 43.99 / 1000.0          # MW, latent at 40 C
    e102_mw = dh_gas + dh_cond

    co2_inter = sum(AZOTH["co2_stage_%d" % i]["outputs"]["power"]["value"] for i in (1, 2, 3)) / 1e6
    e204_mw = AZOTH["co2_stage_4"]["outputs"]["power"]["value"] / 1e6
    h2_inter = H2_COMPRESSION_MW

    cw_mw = e102_mw + co2_inter + e204_mw + h2_inter + 0.5       # 0.5 = trim/utility coolers
    cw_m3_h = cw_mw * 1e6 / (4.186e3 * 10.0) * 3.6               # 10 C rise

    electric = {
        "K-201..K-204 CO2 train": round(sum(AZOTH["co2_stage_%d" % i]["outputs"]["power"]["value"]
                                            for i in (1, 2, 3, 4)) / 1e6, 3),
        "K-101 H2 compressor (nb09 s8)": H2_COMPRESSION_MW,
        "P-101 amine circulation (2 x 100%)": round(2 * AZOTH["p101_amine_circulation"]
                                                    ["outputs"]["power"]["value"] / 1e6, 3),
        "P-201 CO2 pump": 0.0,
        "air coolers, BFW pump, balance of plant (ASSUMPTION)": 0.750,
    }
    electric["total"] = round(sum(v for k, v in electric.items() if k != "total"), 3)
    return {
        "reaction_steam_t_per_h": round(rxn_steam_kg_s * 3.6, 2),
        "reaction_steam_from_e101_t_per_h": round(e101_kg_s * 3.6, 2),
        "reaction_steam_from_e108_t_per_h": round(steam_conv_kg_s * 3.6, 2),
        "reaction_steam_generation_mw": round(rxn_steam_kg_s * (H_STEAM_25 - H_BFW) / 1000.0, 2),
        "bfw_t_per_h": round(rxn_steam_kg_s * 3.6 * 1.02, 2),
        "e101_duty_mw": e101_mw,
        "e108_steam_coil_mw": round(steam_conv_kg_s * (H_STEAM_25 - H_BFW) / 1000.0, 3),
        "amine_reboiler_mw": round(reboiler_mw, 2),
        "amine_reboiler_lp_steam_t_per_h": round(lp_steam_kg_s * 3.6, 1),
        "e107_lp_coil_mw": round(coil_mw, 2),
        "e107_lp_steam_t_per_h": LP_STEAM_T_PER_H,
        "e102_duty_mw": round(e102_mw, 2),
        "co2_intercooler_mw": round(co2_inter, 3),
        "e204_final_cooler_mw": round(e204_mw, 3),
        "cooling_water_mw": round(cw_mw, 2),
        "cooling_water_m3_per_h": round(cw_m3_h, 0),
        "instrument_air_nm3_per_h": 300.0,
        "electric_mw_by_user": electric,
    }


# ---------------------------------------------------------------------------------------------
# 2. Vessel hand basis (Souders-Brown) -- ASSUMPTION A-11
# ---------------------------------------------------------------------------------------------
def souders_brown(name, m_dot, rho_g, rho_l, k=0.107):
    v = k * math.sqrt((rho_l - rho_g) / rho_g)
    q = m_dot / rho_g
    area = q / v if v > 0 else float("nan")
    d = math.sqrt(4.0 * area / math.pi)
    return {"tag": name, "v_sb_m_s": round(v, 3), "q_m3_s": round(q, 4),
            "required_d_m": round(d, 3)}


def gas_density(p_pa, t_k, mw_kg_mol, z):
    return p_pa * mw_kg_mol / (z * R_GAS * t_k)


def vessels(tail_lhv_mw=TAIL_GAS_LHV_MW):
    # V-101 sees the whole gas rate: 8.244 t/h = 2.290 kg/s at 111.30 MW
    v101 = souders_brown("V-101", (TOTAL_NG_MW * 3.6 / NG_LHV_MJ_PER_KG) / 3.6,
                         gas_density(25e5, 313.15, 0.017128, 0.85), 995.0)
    v101["selected_d_m"] = 0.9
    v101["selected_tt_m"] = 2.6

    v102 = souders_brown("V-102", 6.16 * SCALE, gas_density(31e5, 313.15, 0.0155, 0.88), 995.0)
    cond_m3_h = LTS_OUT["water"] * SCALE * 0.018015 * 3600.0 / 995.0
    v102["selected_d_m"] = 1.2
    v102["selected_tt_m"] = 3.6
    v102["condensate_m3_per_h"] = round(cond_m3_h, 2)

    t101_q = 397.3 * SCALE * R_GAS * 313.15 / 31e5
    t101 = {"tag": "T-101", "q_m3_s": round(t101_q, 4), "u_m_s": 1.2,
            "required_d_m": round(math.sqrt(4 * (t101_q / 1.2) / math.pi), 3),
            "selected_d_m": 1.0, "packed_height_m": 12.0, "tt_height_m": 15.0}
    fuel_kg_s = (FUEL_SHARE_MW + tail_lhv_mw) * 1e6 / (NG_LHV_MJ_PER_KG * 1e6)
    t103_q = fuel_kg_s * 21.1 / 1.09                      # flue gas at 50 C, 3 vol% O2 dry
    t103 = {"tag": "T-103", "q_m3_s": round(t103_q, 2), "u_m_s": 2.5,
            "required_d_m": round(math.sqrt(4 * (t103_q / 2.5) / math.pi), 3),
            "selected_d_m": 3.2, "packed_height_m": 14.0, "tt_height_m": 18.0}
    return {"V-101": v101, "V-102": v102, "T-101": t101, "T-103": t103}


# ---------------------------------------------------------------------------------------------
# 3. Catalyst / bed volumes and the reformer tube count
# ---------------------------------------------------------------------------------------------
def beds(process_duty_mw):
    def vol_flow(t_k, p_bar, n_mol_s=PROD_N):
        return n_mol_s * R_GAS * t_k / (p_bar * 1e5) * 3600.0     # m3/h

    hts_q = vol_flow(623.15, 25.0)
    lts_q = vol_flow(473.15, 25.0)
    hts_v = hts_q / 4000.0
    lts_v = lts_q / 2000.0

    tubes_250 = process_duty_mw * 1000.0 / 250.0
    tubes_200 = process_duty_mw * 1000.0 / 200.0

    y_h2o = 0.07375 / 40.1
    water_kg_h = CO2_MOL * y_h2o * 0.018015 * 3600.0
    sieve_kg = water_kg_h * 8.0 / 0.20
    sieve_m3 = sieve_kg / 650.0

    return {
        "R-102_hts_vol_m3_h": round(hts_q, 1), "R-102_hts_catalyst_m3": round(hts_v, 3),
        "R-103_lts_vol_m3_h": round(lts_q, 1), "R-103_lts_catalyst_m3": round(lts_v, 3),
        "R-101_tubes_at_250kW": round(tubes_250, 1), "R-101_tubes_at_200kW": round(tubes_200, 1),
        "R-101_tubes_selected": 144,
        "V-201_water_inlet_mol_fraction": round(y_h2o, 5),
        "V-201_water_kg_per_h": round(water_kg_h, 2),
        "V-201_sieve_m3_per_bed": round(sieve_m3, 3),
        "V-201_sieve_m3_total": round(2 * sieve_m3, 3),
    }


# ---------------------------------------------------------------------------------------------
# 4. Assemble
# ---------------------------------------------------------------------------------------------
def main():
    ref = reformer_island()
    util = steam_and_utilities()
    ves = vessels()
    bed = beds(ref["process_duty_mw"])
    syngas_co2_t_h = AMINE_SYNGAS_CO2_T_PER_H                 # 12.029 t/h from the LTS
    syngas_co2_mol_s = syngas_co2_t_h / 44.01 / 3.6           # 75.92 mol/s
    flue_co2_t_h = AMINE_FLUE_CO2_T_PER_H                     # 10.386 t/h
    amine_flue_reboiler = flue_co2_t_h * AMINE_GJ_PER_T / 3.6        # 8.655 MW
    amine_syngas_reboiler = syngas_co2_t_h * AMINE_GJ_PER_T / 3.6    # 10.024 MW

    # the two amine loops scale with the CO2 they carry (the pump powers scale with flow at a
    # fixed head; the recorded azoth result is 83.3 kW per syngas pump at 250 m3/h, A-17)
    flue_removed_t_h = 0.7841 * flue_co2_t_h                  # 8.145 t/h, the 90 % overall
    p101_flow_m3_h = 250.0 * syngas_co2_t_h / 11.863
    p101_mw = 2 * AZOTH["p101_amine_circulation"]["outputs"]["power"]["value"] / 1e6 \
        * p101_flow_m3_h / 250.0
    p102_flow_m3_h = 172.1 * flue_removed_t_h / 6.26
    p102_mw = 0.12 * p102_flow_m3_h / 172.1
    util["electric_mw_by_user"]["P-101 amine circulation (2 x 100%)"] = round(p101_mw, 3)
    util["electric_mw_by_user"]["P-102 flue amine circulation (2 x 100%)"] = round(p102_mw, 3)
    util["electric_mw_by_user"]["total"] = round(
        sum(v for k, v in util["electric_mw_by_user"].items() if k != "total"), 3)

    co2_power = [AZOTH["co2_stage_%d" % i]["outputs"]["power"]["value"] / 1e6 for i in (1, 2, 3, 4)]
    co2_temps = [AZOTH["co2_stage_%d" % i]["outputs"]["outlet_t"]["value"] for i in (1, 2, 3, 4)]
    dens = AZOTH["co2_dense_state"]["outputs"]["density_kg_per_m3"]["value"]
    zfinal = AZOTH["co2_dense_state"]["outputs"]["z_factor"]["value"]

    equipment = [
        {"tag": "V-101", "service": "Natural-gas knock-out drum", "duty_mw": 0.0,
         "size": "D 0.9 m x 2.6 m T/T (required %.2f m)" % ves["V-101"]["required_d_m"],
         "design_p_barg": 40.0, "design_t_c": 100.0, "material": "SA-516-70N + 3 mm CA, 316L mesh",
         "calc_id": None, "basis": "ASSUMPTION A-11 Souders-Brown K=0.107 m/s, rho_g 19.4, "
                                   "m 2.290 kg/s (8.244 t/h) at 111.30 MW",
         "verification": "hand basis (process.gas_scrubber refused, see failed_attempts)",
         "warnings": ["no azoth id covers this size"]},
        {"tag": "A-101", "service": "ZnO desulphurisation guard", "duty_mw": 0.0,
         "size": "1.5 m3 catalyst, D 1.0 m x 2.5 m", "design_p_barg": 40.0, "design_t_c": 400.0,
         "material": "316L catalyst / CS shell + CA", "calc_id": None,
         "basis": "frozen basis (task brief); LHSV check not run", "verification": "basis value",
         "warnings": ["sulphur capacity and LHSV not checked"]},
        {"tag": "E-103", "service": "Reformer feed/effluent exchanger (HAZ-13)", "duty_mw": ref["e103_duty_mw"],
         "size": "hot side 850 -> 650 C, cold side 227 -> %.0f C, approach %.0f K; UA not sized"
                 % (ref["e103_feed_out_k"] - 273.15, ref["e103_approach_k"]),
         "design_p_barg": 30.0, "design_t_c": 600.0, "material": "316L tubes / CS + CA shell (creep range)",
         "calc_id": "process.heater (see AZOTH_PENDING) / derived: cp arithmetic",
         "basis": "process.heater, 540.0833 mol/s, 1123.15 -> 923.15 K",
         "verification": "partially_verified (azoth process.heater, 4.0240 MW)",
         "warnings": ["no UA/LMTD", "tube-leak case in both directions not yet analysed (HAZ-12)"]},
        {"tag": "E-101", "service": "Reformer waste-heat boiler / steam drum (corrected)", "duty_mw": ref["e101_duty_mw"],
         "size": "%.2f t/h saturated steam at 25 bara (was 18.5 t/h at 12.17 MW)" % ref["e101_steam_t_per_h"],
         "design_p_barg": 30.0, "design_t_c": 300.0, "material": "CS + CA, 316L ferrules",
         "calc_id": "process.heater (products 923.15 -> 623.15 K, 540.0833 mol/s)",
         "basis": "ASSUMPTION A-26 IF97 enthalpy 2802.3-440.2 kJ/kg; duty = the products' heat above "
                  "the 350 C HTS inlet",
         "verification": "partially_verified (azoth process.heater, 5.6999 MW)",
         "warnings": ["rev B correction: the effluent holds %.3f MW above the 350 C HTS inlet, "
                      "so E-101 cannot raise %.2f t/h; the balance is E-108 (%.2f t/h)"
                      % (ref["effluent_recovered_mw"], ref["reaction_steam_t_per_h"],
                         ref["convection_steam_coil_t_per_h"])]},
        {"tag": "E-108", "service": "Convection-section reaction-steam coil (HAZ-13)", "duty_mw": ref["convection_steam_coil_mw"],
         "size": "%.2f t/h saturated steam at 25 bara from BFW 105 C" % ref["convection_steam_coil_t_per_h"],
         "design_p_barg": 30.0, "design_t_c": 350.0, "material": "CS + CA",
         "calc_id": None, "basis": "ASSUMPTION A-26/A-28: %.3f - E-101 = the steam deficit fired "
                                   "in the convection section" % REACTION_STEAM_MW,
         "verification": "derived", "warnings": ["no LMTD/UA; coil position in the flue path not fixed"]},
        {"tag": "E-106", "service": "Convection-section feed preheat coil (HAZ-13)", "duty_mw": ref["convection_feed_coil_mw"],
         "size": "mixed feed %.0f -> 550 C at 25 bara" % (ref["e103_feed_out_k"] - 273.15),
         "design_p_barg": 30.0, "design_t_c": 600.0, "material": "CS + CA / 316L (steam side)",
         "calc_id": None, "basis": "ASSUMPTION A-24 cp 35.5 J/mol/K",
         "verification": "derived", "warnings": ["no LMTD/UA"]},
        {"tag": "E-107", "service": "Convection-section LP reboiler-steam coil (HAZ-53)", "duty_mw": ref["lp_coil_mw"],
         "size": "%.1f t/h saturated steam at 2.5 bara from BFW 105 C (exact demand %.1f t/h)"
                 % (ref["lp_steam_t_per_h"], ref["lp_steam_exact_t_per_h"]),
         "design_p_barg": 6.0, "design_t_c": 200.0, "material": "CS + CA",
         "calc_id": None, "basis": "ASSUMPTION A-26 IF97 2716.4-440.2 kJ/kg at 2.5 bara",
         "verification": "derived",
         "warnings": ["the convection section holds only %.2f MW of the %.2f MW demanded at a 150 C "
                      "stack: %.2f MW (%.1f t/h) needs an auxiliary package boiler or a hotter stack"
                      % (ref["flue_heat_1273_423_mw"], ref["convection_demand_mw"],
                         ref["lp_coil_shortfall_mw"],
                         ref["lp_coil_shortfall_mw"] / ((H_STEAM_2P5 - H_BFW) / 1000.0) * 3.6)]},
        {"tag": "R-101", "service": "Fired steam-methane reformer", "duty_mw": ref["process_duty_mw"],
         "size": "%d tubes (screening range %.0f-%.0f at 200-250 kW/tube); fired duty %.1f MW incl. "
                 "the LP coil" % (bed["R-101_tubes_selected"], bed["R-101_tubes_at_200kW"],
                                  bed["R-101_tubes_at_250kW"], ref["fired_duty_mw"]),
         "design_p_barg": 30.0, "design_t_c": 900.0, "material": "HK40/HP40-Mod centrifugally cast",
         "calc_id": "process.heater", "verification": "partially_verified energy balance + hand terms",
         "warnings": ["tube count is a screening basis, not a heater design", "no azoth fired-heater id",
                      "fired efficiency 0.90 is A-28, judgment"]},
        {"tag": "R-102", "service": "High-temperature shift (Fe-Cr)", "duty_mw": 0.0,
         "size": "%.2f m3 catalyst (%.0f m3/h at GHSV 4000/h), D 0.5 m x 1.2 m"
                 % (bed["R-102_hts_catalyst_m3"], bed["R-102_hts_vol_m3_h"]),
         "design_p_barg": 30.0, "design_t_c": 450.0, "material": "CS + CA / Fe-Cr catalyst",
         "calc_id": None, "basis": "ASSUMPTION A-13 GHSV 4000 h-1 at 350 C, 25 bar",
         "verification": "hand basis", "warnings": ["no kinetics; equilibrium only (A13/A31)"]},
        {"tag": "R-103", "service": "Low-temperature shift (Cu-Zn)", "duty_mw": 0.0,
         "size": "%.2f m3 catalyst (%.0f m3/h at GHSV 2000/h), D 0.6 m x 1.5 m"
                 % (bed["R-103_lts_catalyst_m3"], bed["R-103_lts_vol_m3_h"]),
         "design_p_barg": 30.0, "design_t_c": 300.0, "material": "CS + CA / Cu-Zn catalyst",
         "calc_id": None, "basis": "ASSUMPTION A-13 GHSV 2000 h-1 at 200 C, 25 bar",
         "verification": "hand basis", "warnings": ["Cu-Zn needs guard against condensation"]},
        {"tag": "E-104", "service": "HTS/LTS intercooler (BFW preheat) - added rev B for the flowsheet tag",
         "duty_mw": round(520.192 * 33.0 * 150.0 / 1e6, 3),
         "size": "HTS outlet 350 -> 200 C, 520.19 mol/s",
         "design_p_barg": 30.0, "design_t_c": 400.0, "material": "CS + CA / 316L tubes",
         "calc_id": None, "basis": "ASSUMPTION A-24 cp 33 J/mol/K: 520.192 x 33 x 150 / 1000 = "
                                   "2.575 MW",
         "verification": "hand basis",
         "warnings": ["no LMTD/UA", "the rev A equipment table had no tag for the HTS->LTS cooling; "
                      "the flowsheet used E-104, now in the table"]},
        {"tag": "E-102", "service": "Process-gas cooler to 40 C", "duty_mw": util["e102_duty_mw"],
         "size": "U-tube/plate-fin, LMTD not sized", "design_p_barg": 35.0, "design_t_c": 250.0,
         "material": "316L tubes (wet CO2 + condensate)", "calc_id": None,
         "basis": "ASSUMPTION A-14 cp_avg 33 J/mol/K + latent 43.99 kJ/mol",
         "verification": "hand basis", "warnings": ["no LMTD/UA; wet CO2 corrosion needs 316L"]},
        {"tag": "V-102", "service": "Process condensate drum", "duty_mw": 0.0,
         "size": "D 1.2 m x 3.6 m T/T (required 0.72 m), %.1f m3/h condensate (8.72 t/h)"
                 % ves["V-102"]["condensate_m3_per_h"],
         "design_p_barg": 35.0, "design_t_c": 100.0, "material": "316L / CS + CA",
         "calc_id": None, "basis": "ASSUMPTION A-11 Souders-Brown + 5 min holdup",
         "verification": "hand basis",
         "warnings": ["no azoth id", "HAZ-21: hmb condensate corrected to 8.722 t/h (was 2.4222 t/h)"]},
        {"tag": "T-101", "service": "Syngas amine absorber", "duty_mw": 0.0,
         "size": "D 1.0 m (required 0.60 m), 12 m packing, 15 m T/T, %.2f mol/s CO2 in"
                 % syngas_co2_mol_s,
         "design_p_barg": 33.0, "design_t_c": 80.0, "material": "316L (amine, wet CO2)",
         "calc_id": None, "basis": "ASSUMPTION A-15 u_s 1.2 m/s, 20 stages x 0.6 m",
         "verification": "hand basis", "warnings": ["no amine model in azoth; vendor guarantee (A10/A22)"]},
        {"tag": "T-102", "service": "Syngas amine stripper + reboiler", "duty_mw": round(amine_syngas_reboiler, 3),
         "size": "D 1.2 m x 18 m T/T; reboiler %.3f t/h x 3.0 GJ/t" % syngas_co2_t_h, "design_p_barg": 5.0,
         "design_t_c": 150.0, "material": "316L", "calc_id": None,
         "basis": "ASSUMPTION A-22 3.0 GJ/t (vendor 2.5-4.0)", "verification": "hand basis",
         "warnings": ["steam supplied by E-107 (2.5 bara) via the LP header"]},
        {"tag": "T-103", "service": "Flue-gas amine absorber", "duty_mw": 0.0,
         "size": "D 3.2 m, 14 m packing, 18 m T/T; %.3f t/h CO2 at 9.41 kPa dry (A19)"
                 % flue_co2_t_h, "design_p_barg": 0.5,
         "design_t_c": 90.0, "material": "316L + FRP option",
         "calc_id": None, "basis": "ASSUMPTION A-15 u_s 2.5 m/s, flue 23.8 kg/s at 50 C",
         "verification": "hand basis",
         "warnings": ["3 vol% O2 / NOx degrade solvent (A32)",
                      "HAZ-18: a poorer PSA recovery raises the tail-gas LHV and lowers the flue "
                      "load (hmb psa_recovery_band); the 3.0 GJ/t duty on a 9.4 kPa stream is "
                      "optimistic, 4.0 GJ/t is realistic (O-6)"]},
        {"tag": "T-104", "service": "Flue amine stripper + reboiler", "duty_mw": round(amine_flue_reboiler, 3),
         "size": "D 1.0 m x 16 m T/T; %.3f t/h x 3.0 GJ/t (%.2f MW at 4.0 GJ/t)"
                 % (flue_co2_t_h, flue_co2_t_h * 4.0 / 3.6), "design_p_barg": 5.0,
         "design_t_c": 150.0, "material": "316L", "calc_id": None,
         "basis": "ASSUMPTION A-22 3.0 GJ/t", "verification": "hand basis",
         "warnings": ["HAZ-34: at 9.41 kPa the specific duty sits at the top of 2.5-4.0 GJ/t; "
                      "%.2f MW total at 4.0 GJ/t" % (AMINE_CO2_T_PER_H * 4.0 / 3.6)]},
        {"tag": "V-103", "service": "PSA hydrogen purification", "duty_mw": 0.0,
         "size": "VENDOR: 10 beds, 31 bara, 2 min cycle, 0.90 recovery (0.85-0.92)",
         "design_p_barg": 35.0, "design_t_c": 60.0, "material": "CS + CA / 316L internals",
         "calc_id": None, "basis": "VENDOR DATA (A05, A29)", "verification": "vendor guarantee",
         "warnings": ["no azoth PSA model; recovery is a guarantee, not a result",
                      "HAZ-38: 2.0 t/h needs recovery >= 0.9124; at 0.85 the product is 1.863 t/h"]},
        {"tag": "K-101", "service": "H2 product compressor, 2 stages", "duty_mw": 0.882,
         "size": "31 -> 46.915 -> 71 bara, intercooled 40 C, %.2f mol/s" % (0.90 * 306.1745), "design_p_barg": 80.0,
         "design_t_c": 150.0, "material": "316L / ASME B31.12", "calc_id": None,
         "basis": "frozen basis nb09 s8 (GERG-2008-H2, 75% isentropic) scaled by the feed ratio "
                  "1.013794; interstage corrected from 45.8 to 46.915 bara (core_h2 least-power split)",
         "verification": "basis value (core_h2_results 0.852 MW x 1.013794 = 0.864; the closure "
                         "carries 0.870 x 1.013794 = 0.882)",
         "warnings": ["process.compressor resolves PR cubic, which cannot reproduce a GERG H2 duty; "
                      "not re-run", "0.882 vs 0.864: the H2 duty is 0.018 MW above the core_h2 "
                      "result it scales from"]},
        {"tag": "K-201", "service": "CO2 compressor stage 1", "duty_mw": round(co2_power[0], 3),
         "size": "1.9 -> 5.25 bara, %.1f C discharge" % (co2_temps[0] - 273.15),
         "design_p_barg": 8.0, "design_t_c": 180.0, "material": "CS + CA (dry) / 316L (wet)",
         "calc_id": "process.compressor", "verification": "partially_verified",
         "warnings": ["PR cubic EOS; near-critical density screened by eos.co2_srk_density",
                      "RANGE_CHECK_SKIPPED"]},
        {"tag": "E-201", "service": "CO2 intercooler 1", "duty_mw": round(co2_power[0], 3),
         "size": "to 40 C", "design_p_barg": 8.0, "design_t_c": 180.0,
         "material": "316L (wet CO2, carbonic acid)", "calc_id": "process.compressor",
         "basis": "ASSUMPTION A-16 duty = stage shaft power, all work rejected",
         "verification": "derived from a partially_verified power", "warnings": ["no LMTD/UA"]},
        {"tag": "K-202", "service": "CO2 compressor stage 2", "duty_mw": round(co2_power[1], 3),
         "size": "5.25 -> 14.5 bara, %.1f C discharge" % (co2_temps[1] - 273.15),
         "design_p_barg": 20.0, "design_t_c": 180.0, "material": "CS + CA / 316L",
         "calc_id": "process.compressor", "verification": "partially_verified",
         "warnings": ["PR cubic EOS", "RANGE_CHECK_SKIPPED"]},
        {"tag": "E-202", "service": "CO2 intercooler 2", "duty_mw": round(co2_power[1], 3),
         "size": "to 40 C", "design_p_barg": 20.0, "design_t_c": 180.0, "material": "316L",
         "calc_id": "process.compressor", "basis": "ASSUMPTION A-16", "verification": "derived",
         "warnings": ["no LMTD/UA"]},
        {"tag": "K-203", "service": "CO2 compressor stage 3", "duty_mw": round(co2_power[2], 3),
         "size": "14.5 -> 40.1 bara, %.1f C discharge" % (co2_temps[2] - 273.15),
         "design_p_barg": 50.0, "design_t_c": 200.0, "material": "CS + CA (dry after V-201)",
         "calc_id": "process.compressor", "verification": "partially_verified",
         "warnings": ["PR cubic EOS", "RANGE_CHECK_SKIPPED"]},
        {"tag": "E-203", "service": "CO2 intercooler/aftercooler 3", "duty_mw": round(co2_power[2], 3),
         "size": "to 40 C, upstream of V-201", "design_p_barg": 50.0, "design_t_c": 200.0,
         "material": "316L", "calc_id": "process.compressor", "basis": "ASSUMPTION A-16",
         "verification": "derived", "warnings": ["no LMTD/UA"]},
        {"tag": "V-201", "service": "CO2 dehydration, mol sieve", "duty_mw": 0.0,
         "size": "%.1f m3 sieve total (2 x %.1f m3), %.0f ppmv H2O in at 40 bara/40 C, <50 ppmv out"
                 % (bed["V-201_sieve_m3_total"], bed["V-201_sieve_m3_per_bed"],
                    bed["V-201_water_inlet_mol_fraction"] * 1e6),
         "design_p_barg": 50.0, "design_t_c": 120.0, "material": "CS + CA, 316L internals",
         "calc_id": None, "basis": "ASSUMPTION A-23: 8 h cycle, 20 kg water/100 kg sieve, 650 kg/m3",
         "verification": "hand basis", "warnings": ["regeneration gas and cycle not designed"]},
        {"tag": "K-204", "service": "CO2 compressor stage 4", "duty_mw": round(co2_power[3], 3),
         "size": "40.1 -> 111 bara, %.1f C discharge" % (co2_temps[3] - 273.15),
         "design_p_barg": 130.0, "design_t_c": 200.0, "material": "CS + CA (dry CO2)",
         "calc_id": "process.compressor", "verification": "partially_verified",
         "warnings": ["PR cubic EOS; the discharge is above Pc 73.8 bar, so a cubic Z is the weakest "
                      "number in the train"]},
        {"tag": "E-204", "service": "CO2 product cooler to 20 C", "duty_mw": round(co2_power[3], 3),
         "size": "111 bara, 413.7 -> 293.15 K, %.1f m3/h dense CO2" % (CO2_CAPTURED_T_PER_H * 1000.0 / dens),
         "design_p_barg": 130.0,
         "design_t_c": 120.0, "material": "CS + CA (dry), -29 C minimum metal temperature",
         "calc_id": "process.compressor", "basis": "ASSUMPTION A-16", "verification": "derived",
         "warnings": ["no LMTD/UA"]},
        {"tag": "P-201", "service": "CO2 pump", "duty_mw": 0.0,
         "size": "NOT REQUIRED: the 4-stage train reaches 111 bara", "design_p_barg": 130.0,
         "design_t_c": 60.0, "material": "316L", "calc_id": None,
         "basis": "ASSUMPTION A-18: a 3-stage + pump scheme was not evaluated", "verification": "n/a",
         "warnings": ["a 3-stage to ~57 bar + pump alternative could cut ~0.2 MW; option study"]},
        {"tag": "P-101 A/B", "service": "Amine circulation pumps", "duty_mw": round(p101_mw, 3),
         "size": "%.0f m3/h at 90 m each, 2 x 100%%" % p101_flow_m3_h,
         "design_p_barg": 10.0, "design_t_c": 80.0,
         "material": "316L", "calc_id": "hydraulics.pump_power", "verification": "partially_verified",
         "warnings": ["flow and head are ASSUMPTION A-17; the recorded 250 m3/h azoth call is "
                      "scaled with the syngas CO2 load (%.1f %%) and the head is assumed constant"
                      % (100 * (p101_flow_m3_h / 250.0 - 1.0))]},
        {"tag": "P-102 A/B", "service": "Flue-gas amine circulation pumps (HAZ-30)", "duty_mw": round(p102_mw, 3),
         "size": "%.0f m3/h at 60 m each, 2 x 100%% (calculation below)" % p102_flow_m3_h,
         "design_p_barg": 6.0,
         "design_t_c": 80.0, "material": "316L", "calc_id": "hydraulics.pump_power",
         "verification": "partially_verified (power scaled from the P-101 unit rate)",
         "warnings": ["flow from ASSUMPTION A-29 (loading swing 0.20 mol/mol, 30 wt% MEA); head is an "
                      "assumption; the flue pumps were absent from the rev A equipment table",
                      "the flow scales with the 8.145 t/h flue removal at 22.414 t/h produced"]},
        {"tag": "K-100", "service": "NG inlet compressor (conditional, HAZ-03)", "duty_mw": 0.0,
         "size": "NOT INSTALLED: required only if the gate pressure is below 25 bara", "design_p_barg": 45.0,
         "design_t_c": 100.0, "material": "CS + CA", "calc_id": None,
         "basis": "HAZ-03: conditional on the contractual minimum gate pressure", "verification": "n/a",
         "warnings": ["not costed, not scheduled, not in the relief register"]},
        {"tag": "E-105", "service": "Trim / utility air cooler", "duty_mw": 0.5,
         "size": "air cooler, ambient -15 to 30 C (A34)", "design_p_barg": 10.0, "design_t_c": 100.0,
         "material": "CS + CA", "calc_id": None, "basis": "ASSUMPTION A-19", "verification": "n/a",
         "warnings": ["fan power 0.2 MW folded into the balance of plant"]},
        {"tag": "Flare / vent", "service": "Relief and blowdown", "duty_mw": 0.0,
         "size": "not sized; PSA tail gas and CO2 vents are the two continuous sources",
         "design_p_barg": 5.0, "design_t_c": 300.0, "material": "CS + CA",
         "calc_id": None, "basis": "outside Q3 scope", "verification": "n/a",
         "warnings": ["relief load study not done in this task"]},
    ]

    claims = [
        {"claim": "Reformer process duty (feed 298 K gas -> products 1123.15 K)",
         "value": ref["process_duty_mw"], "unit": "MW", "calc_id": "process.heater + hand terms",
         "verification": "partially_verified (13.64 MW sensible is azoth; 14.63 MW reaction and "
                         "1.72 MW small terms are hand basis, all at 540.0833 mol/s)",
         "warnings": ["formation enthalpies are NIST/Perry literature values, not azoth"]},
        {"claim": "Reformer fired duty WITH integration (E-103 + E-106 + E-108 + E-107, eta 0.90)",
         "value": ref["fired_duty_mw"], "unit": "MW", "calc_id": "derived: island heat balance",
         "verification": "derived (cp A-24 and IF97 A-26 coefficients; azoth cross-checks recorded)",
         "warnings": ["eta 0.90 is A-28, judgment; the frozen A-08 was 0.80",
                      "the flue holds %.2f MW at a 150 C stack against %.2f MW of convection demand"
                      % (ref["flue_heat_1273_423_mw"], ref["convection_demand_mw"])]},
        {"claim": "Reformer fired duty excluding the LP reboiler coil", "value": ref["fired_duty_excl_lp_coil_mw"],
         "unit": "MW", "calc_id": "derived: island heat balance",
         "verification": "derived", "warnings": ["the frozen cold-feed value was 36.973 MW at 0.80"]},
        {"claim": "E-103 feed/effluent duty", "value": ref["e103_duty_mw"], "unit": "MW",
         "calc_id": "process.heater (540.0833 mol/s, 1123.15 -> 923.15 K)",
         "verification": "partially_verified", "warnings": ["approach %.0f K"
                                                            % ref["e103_approach_k"]]},
        {"claim": "E-101 waste-heat boiler duty (corrected)", "value": ref["e101_duty_mw"], "unit": "MW",
         "calc_id": "process.heater (540.0833 mol/s, 923.15 -> 623.15 K)",
         "verification": "partially_verified",
         "warnings": ["rev A claimed 12.17 MW; the effluent holds %.3f MW between 1123.15 and "
                      "623.15 K, so E-101 raises %.2f t/h of the %.2f t/h reaction steam"
                      % (ref["effluent_recovered_mw"], ref["e101_steam_t_per_h"],
                         ref["reaction_steam_t_per_h"])]},
        {"claim": "Reaction steam raised in the convection section (E-108)",
         "value": ref["convection_steam_coil_mw"], "unit": "MW", "calc_id": "derived",
         "verification": "derived", "warnings": ["%.2f t/h; the balance of the %.2f t/h"
                                                 % (ref["convection_steam_coil_t_per_h"],
                                                    ref["reaction_steam_t_per_h"])]},
        {"claim": "LP reboiler steam coil (E-107)", "value": ref["lp_coil_mw"], "unit": "MW",
         "calc_id": "derived: %.2f t/h at 2.5 bara, IF97 2276.2 kJ/kg" % ref["lp_steam_t_per_h"],
         "verification": "derived",
         "warnings": ["%.2f MW of the coil is outside the flue heat at a 150 C stack"
                      % ref["lp_coil_shortfall_mw"],
                      "the island carries the sizing coil; the 3.0 GJ/t demand is %.2f t/h and a "
                      "%.3f MW coil" % (ref["lp_steam_exact_t_per_h"], ref["lp_coil_demand_mw"])]},
        {"claim": "PSA tail-gas LHV credited to the burners", "value": TAIL_GAS_LHV_MW, "unit": "MW",
         "calc_id": None, "verification": "hand basis (standard LHVs)",
         "warnings": ["LHV of H2/CH4/CO at 298 K; no azoth heating-value id"]},
        {"claim": "Fuel available at the converged basis (external NG + tail gas)",
         "value": ref["fuel_available_mw"], "unit": "MW", "calc_id": None,
         "verification": "hand basis", "warnings": ["35.265 MW fuel NG + 23.606 MW tail gas at "
                                                   "111.30 MW total"]},
        {"claim": "Amine reboiler duty at 3.0 GJ/t on %.3f t/h CO2 entering both absorbers"
                  % AMINE_CO2_T_PER_H,
         "value": util["amine_reboiler_mw"], "unit": "MW", "calc_id": None,
         "verification": "hand basis",
         "warnings": ["A22 vendor range 2.5-4.0 GJ/t: %.2f to %.2f MW"
                      % (AMINE_CO2_T_PER_H * 2.5 / 3.6, AMINE_CO2_T_PER_H * 4.0 / 3.6)]},
        {"claim": "All consumers vs the %.2f MW gross budget (rev C, converged basis)"
                  % ref["fuel_available_mw"], "value": ref["margin_mw"],
         "unit": "MW margin", "calc_id": "derived: island heat balance",
         "verification": "derived",
         "warnings": ["%.2f MW margin at 2.5 GJ/t and %.2f MW at 4.0 GJ/t"
                      % (ref["closure_by_amine_duty"]["2.5"]["margin_mw"],
                         ref["closure_by_amine_duty"]["4.0"]["margin_mw"]),
                      "unrounded residual %.4f MW (the basis solve's own rounding)"
                      % ref["margin_unrounded_mw"]]},
        {"claim": "CO2 train shaft power, 1.9 -> 111 bara, 4 stages", "value": round(sum(co2_power), 3),
         "unit": "MW", "calc_id": "process.compressor", "verification": "partially_verified",
         "warnings": ["PR cubic EOS on pure CO2 up to 111 bara", "RANGE_CHECK_SKIPPED x2 per stage",
                      "78% isentropic is ASSUMPTION A-09",
                      "ONE value: 1.815 (single-stage x4) and 3.50 (vendor 0.19 kWh/kg) withdrawn"]},
        {"claim": "CO2 product density at 111 bara / 20 C", "value": round(dens, 1),
         "unit": "kg/m3", "calc_id": "eos.co2_srk_density", "verification": "partially_verified",
         "warnings": []},
        {"claim": "CO2 product Z at 111 bara / 20 C", "value": round(zfinal, 4), "unit": "-",
         "calc_id": "eos.co2_srk_density", "verification": "partially_verified", "warnings": []},
        {"claim": "CO2 product volumetric flow at 111 bara / 20 C",
         "value": round(CO2_CAPTURED_T_PER_H * 1000.0 / dens, 2), "unit": "m3/h",
         "calc_id": "eos.co2_srk_density",
         "verification": "partially_verified", "warnings": ["nb09 s9 quotes 22.5 m3/h at 18.12 t/h; "
                                                           "at 20.17 t/h it is 25.0 m3/h"]},
        {"claim": "Process steam at 25 bara (S/C 3.0)", "value": util["reaction_steam_t_per_h"],
         "unit": "t/h", "calc_id": None, "verification": "hand basis",
         "warnings": ["E-101 raises %.2f t/h and E-108 %.2f t/h (rev B)"
                      % (util["reaction_steam_from_e101_t_per_h"],
                         util["reaction_steam_from_e108_t_per_h"])]},
        {"claim": "Cooling-water duty / flow", "value": util["cooling_water_m3_per_h"], "unit": "m3/h",
         "calc_id": None, "verification": "hand basis",
         "warnings": ["10 C rise is ASSUMPTION A-19; site allows 5-15 C"]},
        {"claim": "Total electric power (compressors + pumps + BOP)",
         "value": util["electric_mw_by_user"]["total"], "unit": "MW", "calc_id": "process.compressor",
         "verification": "partially_verified for the two compressor duties",
         "warnings": ["A27 puts site power at 5-7 MW; the 0.75 MW BOP line is an ASSUMPTION"]},
        {"claim": "Flue-gas amine solvent circulation (HAZ-30)",
         "value": round(p102_flow_m3_h, 1), "unit": "m3/h", "calc_id": None,
         "verification": "hand basis (A-29)",
         "warnings": ["loading swing 0.20 mol/mol and 30 wt% MEA are assumptions; no azoth amine id",
                      "172.1 m3/h at the 100 MW basis, %.1f m3/h at 8.145 t/h of flue removal"
                      % p102_flow_m3_h]},
    ]

    verdict = {
        "question": "Does the gross fuel/utility budget at the converged 111.30 MW basis "
                    "(%.3f MW fuel NG + %.3f MW PSA tail gas = %.3f MW) cover the reformer, the "
                    "amine reboilers, compression and BFW?"
                    % (FUEL_SHARE_MW, TAIL_GAS_LHV_MW, ref["fuel_available_mw"]),
        "basis_ruling": "rev C: the basis is the converged root of model/basis_solve.json "
                        "(111.30 MW total NG, 386.58 mol/s reformer feed, 2.612 t/h fuel). The fired "
                        "duty is the island heat balance at eta 0.90, carrying E-103, the convection "
                        "feed coil (E-106), the reaction-steam coil (E-108) and the LP reboiler coil "
                        "(E-107); the reboiler steam is raised in the reformer convection section at "
                        "the furnace efficiency.",
        "answer": "YES - at the converged basis the demand is %.3f MW against a %.3f MW gross "
                  "budget: margin %.3f MW (0.00 at the reporting precision). The island fires %.3f "
                  "MW, of which the LP reboiler coil is %.3f MW; the effluent gives E-103 + E-101 "
                  "%.3f MW, so E-108 fires %.3f MW of reaction steam. The 100 MW premise did not "
                  "close: it needed 56.46 MW of demand against 48.286 MW, which is why the basis "
                  "moved."
                  % (ref["consumers_total_mw"], ref["fuel_available_mw"], ref["margin_mw"],
                     ref["fired_duty_mw"], ref["lp_coil_mw"], ref["effluent_recovered_mw"],
                     ref["convection_steam_coil_mw"]),
        "reformer_alone": "the furnace absorbs %.2f MW (radiant %.2f, E-106 %.2f, E-108 %.2f, E-107 "
                          "%.2f) and fires %.2f MW at eta 0.90"
                          % (ref["furnace_absorbed_mw"], ref["radiant_duty_mw"],
                             ref["convection_feed_coil_mw"], ref["convection_steam_coil_mw"],
                             ref["lp_coil_mw"], ref["fired_duty_mw"]),
        "residual": "%.2f MW margin at 3.0 GJ/t; %.2f MW at 2.5 GJ/t and %.2f MW at 4.0 GJ/t (the "
                    "amine band is the remaining exposure, O-6)"
                    % (ref["margin_mw"],
                       ref["closure_by_amine_duty"]["2.5"]["margin_mw"],
                       ref["closure_by_amine_duty"]["4.0"]["margin_mw"]),
        "headline": "integrated demand %.3f MW (furnace %.3f + H2 %.3f + CO2 %.3f + BOP %.3f) "
                    "against a %.3f MW gross budget: margin %.2f MW"
                    % (ref["consumers_total_mw"], ref["fired_duty_mw"], H2_COMPRESSION_MW,
                       CO2_COMPRESSION_MW, BOP_MW, ref["fuel_available_mw"], ref["margin_mw"]),
        "basis_change": "the basis is the converged 111.30 MW (8.244 t/h: 5.632 process + 2.612 "
                        "fuel); demand = budget = %.3f MW with a %.3f MW fired duty. Held at 100 MW "
                        "the same model makes 1.795 t/h, not 2.0."
                        % (ref["consumers_total_mw"], ref["fired_duty_mw"]),
        "flue_check": "the wet flue holds %.2f MW between 1000 C and a 150 C stack at the %.2f MW "
                      "fired duty (process.heater, 20.919 MW at 48.286 MW fuel, scaled by the fired "
                      "duty); the convection coils demand %.2f MW, so %.2f MW (%.1f t/h of LP steam) "
                      "is outside the flue heat and needs an auxiliary package boiler or a hotter "
                      "stack (O-3). The scaling is by fired duty alone; the wet flue volume grows "
                      "22 %% at the re-based fuel split, so a fresh process.heater at the converged "
                      "flue flow would carry more and leave a smaller shortfall."
                      % (ref["flue_heat_1273_423_mw"], ref["fired_duty_mw"],
                         ref["convection_demand_mw"], ref["lp_coil_shortfall_mw"],
                         ref["lp_coil_shortfall_mw"] / ((H_STEAM_2P5 - H_BFW) / 1000.0) * 3.6),
        "steam_note": "the reformer effluent releases %.3f MW between 1123.15 K and the 350 C HTS "
                      "inlet, so E-101 raises %.2f t/h and E-108 raises %.2f t/h of the %.2f t/h "
                      "reaction steam. The LP reboiler steam (%.2f t/h of 2.5 bara sizing steam from "
                      "a %.2f t/h demand) is raised in E-107 in the same convection section."
                      % (ref["effluent_recovered_mw"], ref["e101_steam_t_per_h"],
                         ref["convection_steam_coil_t_per_h"], ref["reaction_steam_t_per_h"],
                         ref["lp_steam_t_per_h"], ref["lp_steam_exact_t_per_h"]),
        "co2_compression_single_value": "%.3f MW (process.compressor x4 at 127.345 mol/s, 0.320 MJ/kg, "
                                        "PR cubic with Z falling to 0.26). The 1.815 MW single-stage "
                                        "estimate is the same train at the ideal-gas stage work "
                                        "(0.361 MJ/kg, +13 %%) and the 3.50 MW vendor bracket "
                                        "(0.19 kWh/kg = 0.684 MJ/kg) stays withdrawn: it is 2.1x "
                                        "the azoth result and ignores the dense phase."
                                        % CO2_COMPRESSION_MW,
        "electric_note": "H2 and CO2 compression are %.3f MW electric (Scope 2 under A27); they are "
                         "counted in the closure only because the ruling charges the electric load "
                         "1:1 as gas (O-2)" % (H2_COMPRESSION_MW + CO2_COMPRESSION_MW),
        "route_to_close": ["the basis is closed at 111.30 MW: 2.0 t/h, 90 % capture, margin 0.00",
                           "hold 100 MW instead and the product falls to 1.795 t/h (-10 %)",
                           "the amine duty at 4.0 GJ/t moves the root to 121.5 MW (O-6)",
                           "an auxiliary package boiler for the %.2f MW of LP steam the convection "
                           "section cannot hold is already priced by field_cost (O-3)"
                           % ref["lp_coil_shortfall_mw"],
                           "pre-reformer or a re-optimised radiant/convection split is the only "
                           "equipment-side lever left"],
    }

    doc = {
        "schema": "azoth-feed09/equipment/2",
        "revision": "Rev C - re-based on the converged 111.30 MW basis (model/basis_solve.json)",
        "case": "AZ-FEED-09",
        "task": "task-7 Q3 rev C - equipment, CO2 train, reformer duty, utilities at 111.30 MW",
        "status": "FEED screening. Every value is screening, not a design deliverable.",
        "basis": "model/basis_solve.json (the converged 111.30 MW root) + the rev B design changes",
        "plan": "D1 chose A (azoth ids + one labelled hand energy balance); rev B added the island "
                "heat balance (HAZ-13, HAZ-53); rev C re-bases the table on the converged basis",
        "rev_c_changes": [
            "feed 381.32 -> 386.58 mol/s (2.000 t/h at PSA 0.90), process duty 29.578 -> 29.986 MW",
            "fuel NG 25.0 -> 35.265 MW (2.612 t/h), total NG 100 -> 111.30 MW",
            "E-103 4.024 MW and E-101 5.700 MW are now the azoth process.heater results",
            "CO2 stages re-run at 127.345 mol/s: 1.794 MW total (was 1.611 at 114.36 mol/s)",
            "amine reboilers 16.781 -> 18.678 MW on 22.414 t/h CO2; flue amine 10.386 t/h",
            "LP coil 17.831 -> 19.846 MW (31.39 t/h sizing case scaled with the gas rate)",
            "energy margin recomputed: 58.871 MW demand against a 58.872 MW budget, 0.00",
        ],
        "rev_b_changes": [
            "E-103 feed/effluent exchanger added (HAZ-13)",
            "E-106 convection feed preheat coil, E-108 convection reaction-steam coil, E-107 "
            "convection LP reboiler-steam coil added (HAZ-13, HAZ-53)",
            "E-101 duty corrected 12.17 -> 5.498 MW (the effluent holds 9.163 MW above 350 C)",
            "K-101 interstage 45.8 -> 46.915 bara (C2)",
            "condensate corrected to 8.722 t/h in hmb_results (HAZ-21)",
            "ONE CO2 compression value 1.611 MW (C3/I2)",
            "flue pumps P-102 added (HAZ-30); K-100 recorded as conditional (HAZ-03)",
        ],
        "equipment": equipment,
        "claims": claims,
        "energy_verdict": verdict,
        "reformer_duty": ref,
        "co2_train": {
            "inlet": {"p_bara": 1.9, "t_c": 45.0, "flow_mol_s": round(CO2_MOL, 2),
                      "flow_t_per_h": CO2_CAPTURED_T_PER_H},
            "stage_pressures_bara": [round(p / 1e5, 2) for p in STAGES_P],
            "stage_power_mw": [round(p, 3) for p in co2_power],
            "stage_discharge_c": [round(t - 273.15, 1) for t in co2_temps],
            "intercooled_c": [40.0, 40.0, 40.0, 20.0],
            "total_power_mw": round(sum(co2_power), 3),
            "specific_work_mj_per_kg": round(sum(co2_power) * 1e6
                                             / (CO2_CAPTURED_T_PER_H * 1000.0 / 3600.0) / 1e6, 3),
            "specific_work_note": "%.3f MW / %.3f kg/s = %.3f MJ/kg for 1.9 -> 111 bara. The "
                                  "1.815 MW value is the same train at the ideal-gas four-stage "
                                  "isentropic work (0.361 MJ/kg, +13 %% at the 100 MW flow); the "
                                  "3.50 MW vendor bracket (0.19 kWh/kg = 0.684 MJ/kg) is withdrawn."
                                  % (sum(co2_power), CO2_CAPTURED_T_PER_H * 1000.0 / 3600.0,
                                     sum(co2_power) * 1e6 / (CO2_CAPTURED_T_PER_H * 1000.0 / 3600.0)
                                     / 1e6),
            "single_value": round(sum(co2_power), 3),
            "superseded": {"1.815": "field_results.compression.train_mw (one stage x4, ideal-gas)",
                           "3.50": "vendor 0.19 kWh/kg, used in the rev A energy closure"},
            "final_density_kg_m3": round(dens, 1),
            "final_z": round(zfinal, 4),
            "pump_needed": False,
            "eos_limitation": "process.compressor resolves the fluid with PR cubic; above Pc = 73.8 bar "
                              "a cubic Z is the weakest number here, and eos.co2_phase finds only the "
                              "gas-like root (nb09 s9 recorded no root at 30 C / 111 bar). The dense "
                              "state is therefore taken from eos.co2_srk_density.",
            "dehydration_basis": "the stripper overhead is water-saturated at 45 C / 1.9 bara "
                                 "(y_H2O = 0.0505, from Psat 0.0959 bar); knock-out after stages 1-3 "
                                 "leaves 0.18 mol% at 40.1 bara / 40 C, and V-201 mol sieve takes that "
                                 "to <50 ppmv before stage 4, so the dense line is dry (A23)",
        },
        "utilities": util,
        "vessels_hand_basis": ves,
        "catalyst_and_beds": bed,
        "azoth_results": AZOTH,
        "azoth_pending": AZOTH_PENDING,
        "failed_attempts": FAILED_ATTEMPTS,
        "assumptions": [
            {"id": "A-08", "text": "fired reformer thermal efficiency 0.80 on process duty "
                                   "(SUPERSEDED by A-28 in rev B)",
             "category": "judgment", "affects": ["rev A fired duty"]},
            {"id": "A-24", "text": "mean cp: feed 35.5 J/mol/K (298-823 K), products 34.4 (1123-623 K), "
                                   "flue 30.6 (stack region)", "category": "judgment",
             "affects": ["E-103", "E-101", "E-106", "fired duty"]},
            {"id": "A-25", "text": "the feed enters the tubes at 823.15 K (550 C), up from the frozen "
                                   "400 C, after E-103 and E-106", "category": "judgment",
             "affects": ["radiant duty", "E-106"]},
            {"id": "A-26", "text": "IAPWS-IF97 steam enthalpies: 25 bara h_g 2802.3, BFW 105 C h_f "
                                   "440.2; 2.5 bara h_g 2716.4 / h_f 535.4 kJ/kg (eos.water_phase "
                                   "ports IF97; the calls are recorded in AZOTH_PENDING)",
             "category": "evidence", "affects": ["E-101", "E-107", "E-108", "LP steam"]},
            {"id": "A-27", "text": "the adiabatic NG + 25 bara 300 C steam mixer outlet is 500 K",
             "category": "judgment", "affects": ["E-103 cold inlet"]},
            {"id": "A-28", "text": "rev B fired efficiency 0.90 on the absorbed duty (150 C stack "
                                   "6.05 %, casing 2 %, margin 1.95 %)",
             "category": "judgment", "affects": ["fired duty", "closure"]},
            {"id": "A-29", "text": "flue amine circulation basis: 30 wt% MEA, 4.96 kmol MEA/m3, "
                                   "rich/lean loading 0.45/0.25, 1.2 design factor (HAZ-30)",
             "category": "judgment", "affects": ["P-102", "T-104"]},
            {"id": "A-09", "text": "CO2 stage isentropic efficiency 0.78, intercooled to 40 C",
             "category": "judgment", "affects": ["CO2 power"]},
            {"id": "A-10", "text": "CO2 train carries pure CO2 after knock-out (water < 0.2 mol%)",
             "category": "applicability", "affects": ["CO2 power", "line materials"]},
            {"id": "A-11", "text": "Souders-Brown K 0.107 m/s with mesh pad for V-101/V-102",
             "category": "judgment", "affects": ["V-101", "V-102"]},
            {"id": "A-12", "text": "E-101 steam enthalpy 2802.3-440.2 kJ/kg (25 bara sat, BFW 105 C)",
             "category": "judgment", "affects": ["E-101 duty"]},
            {"id": "A-13", "text": "shift GHSV 4000 h-1 (HTS) and 2000 h-1 (LTS)",
             "category": "judgment", "affects": ["R-102", "R-103"]},
            {"id": "A-14", "text": "E-102 cp_avg 33 J/mol/K and 43.99 kJ/mol latent at 40 C",
             "category": "judgment", "affects": ["E-102 duty", "cooling water"]},
            {"id": "A-15", "text": "absorber superficial gas velocity 1.2 m/s (syngas), 2.5 m/s (flue)",
             "category": "judgment", "affects": ["T-101", "T-103"]},
            {"id": "A-16", "text": "intercooler duty equals the stage shaft power",
             "category": "consistency", "affects": ["E-201..E-204"]},
            {"id": "A-17", "text": "amine circulation 250 m3/h at 90 m, rho 1020, eta 0.75",
             "category": "judgment", "affects": ["P-101"]},
            {"id": "A-18", "text": "no CO2 pump: 4-stage compression reaches 111 bara",
             "category": "judgment", "affects": ["P-201"]},
            {"id": "A-19", "text": "cooling water 10 C rise; instrument air 300 Nm3/h; 0.75 MW BOP",
             "category": "judgment", "affects": ["utilities"]},
            {"id": "A-30", "text": "rev C re-basing method: every item that scales with throughput "
                                   "is set from the converged basis (386.58 mol/s feed, 111.30 MW "
                                   "total NG, 22.414 t/h CO2); the duty and size of an item that "
                                   "does not scale is left as it was and named in the row",
             "category": "applicability", "affects": ["the whole table"]},
            {"id": "A-31", "text": "the LP reboiler coil is carried as the 28.2 t/h sizing case "
                                   "scaled with the total gas rate (31.39 t/h, 19.846 MW), which is "
                                   "basis_solve.py's construction; the 3.0 GJ/t demand at 22.41 t/h "
                                   "is 30.84 t/h and a 19.497 MW coil, so the island carries 0.35 MW "
                                   "of extra coil duty",
             "category": "consistency", "affects": ["E-107", "fired duty", "energy margin"]},
        ],
        "gaps": [
            "no azoth fired-heater duty/radiant-flux id: process.fired_heater_duty_screening is a "
            "skill, not a calculation id in this checkout",
            "no azoth amine, PSA, mol-sieve, reformer-tube or fired-heater mechanical id",
            "process.gas_scrubber refused its feed record twice; no vessel carries an azoth size",
        ],
        "script": "model/process_equipment.py",
    }

    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=2, sort_keys=False)
        fh.write("\n")
    print("wrote", OUT)
    print(json.dumps(verdict, indent=2))
    return doc


if __name__ == "__main__":
    main()
