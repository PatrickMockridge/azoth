#!/usr/bin/env python3
"""AZ-FEED-09 Q1 (balance half): heat and material balance, capture split, fuel and flue balance.

REV C (REBASIS TO 111.30 MW): the basis constants are now the converged root of
model/basis_solve.json, not the frozen 100 MW premise:

    FEED_N        386.58 mol/s  (was 381.32; 2.000 t/h at PSA 0.90)
    TOTAL_NG_MW   111.30 MW LHV (was 100.0)
    PROCESS_NG_MW 75.0 x 386.58/381.32 = 76.035 MW (5.632 t/h)
    FUEL_NG_MW    111.30 - 76.035 = 35.265 MW (2.612 t/h)
    CO2 produced  22.41 t/h, captured 20.17, emitted 2.24 (was 20.14 / 18.12 / 2.01)

and the island carries the azoth E-103 (4.0240 MW) and E-101 (5.6999 MW) duties at the 2.0 t/h
feed, the reaction steam scaled with the feed (12.338 MW) and the LP reboiler coil as the
28.2 t/h sizing case scaled with the total gas rate (19.846 MW at 111.30 MW), which is the
construction model/basis_solve.py used. Every constant below is an azoth result from the same
ids at the new conditions; the calc ids and inputs are recorded beside them.

REV B (after the independent HAZOP): this file now carries

  * the reformer ISLAND balance with the E-103 feed/effluent exchanger, the convection-section
    feed preheat coil (E-106), the convection-section reaction-steam coil (E-108) and the
    convection-section LP reboiler-steam coil (E-107), and a fired duty derived from that balance
    (HAZ-13, HAZ-53);
  * the PSA recovery band and the product it holds (HAZ-38);
  * the flue-gas amine duty at 3.0 and 4.0 GJ/t and the 75.7 % removal the 90 % overall needs
    (HAZ-18, HAZ-30, HAZ-34);
  * the corrected condensate flow (8.722 t/h, not 2.4222 t/h: the 3.6e-3 factor is kg/s, HAZ-21);
  * ONE CO2 compression value, 1.611 MW, replacing 1.611 / 1.815 / 3.50.

Method
------
Every process number is an azoth calculation, run through the same bridge an agent uses:

    python -m azoth.harness run <calc_id> --inputs-json '<json>'

    process.gibbs_reactor  SMR (1123.15 K), HTS (623.15 K), LTS (473.15 K), all at 25 bara
    eos.pt_flash          knockout at 40 C and 31 bara
    process.compressor    the four CO2 stages, 1.9 -> 111 bara, intercooled to 40 C

Everything else in this file is arithmetic on those results or a labelled ASSUMPTION, and is
labelled "derived" in the JSON; it is never presented as an azoth result.

The island heat balance is a cp/steam-table screening balance. Its coefficients are the
ASSUMPTIONS A-24 (mean cp: feed 35.5, products 34.4, flue 30.6 J/mol/K) and A-26 (IAPWS-IF97
steam enthalpies, the formulation azoth's eos.water_phase ports: 25 bara h_g 2802.3, BFW 105 C
h_f 440.2, 2.5 bara h_g 2716.4 / h_f 535.4 kJ/kg). Since the re-basing, E-103 (4.0240 MW) and
E-101 (5.6999 MW) are the azoth process.heater results themselves, not cp estimates, and the
feed-side and convection coils are cp arithmetic around them. The script ALSO calls
process.heat_exchanger for E-103 and the flue-gas enthalpy and eos.water_phase for the steam
states, and records them in the "azoth_crosscheck" block so the two views are visible, not hidden.

Two things a reader must know before using the output:

1. The WGS stages are equilibrated over the FOUR WGS species only. Bounding methane as a
   species lets Gibbs minimisation run methanation at 350 C (532.73 -> 387.53 mol/s), which a
   WGS bed does not do. Methane is carried through as inert, which is what notebook 09's
   constant 19.621 mol/s implies. This is asserted in check_wgs_species_set().
2. The fuel NG is the external gas the converged closure leaves after the reformer feed:
   35.265 MW = 2.612 t/h of the 111.30 MW total, with 23.606 MW of PSA tail-gas LHV credited
   to the same burners (gross 58.871 MW). Its carbon is 7.10 t/h of CO2, and with the tail
   gas's 3.28 t/h it puts the flue amine at 10.39 t/h.
3. The syngas amine sits AHEAD of the PSA, so the tail gas is CO2-free and its 3.28 t/h is a
   carbon figure (methane + CO that burn to CO2), not CO2 already in the stream.
4. This script needs no solver of its own; it fails loudly if a stage does not converge.

Run from the repository root:

    python case-studies/azoth-feed-09/model/process_hmb.py            # print the table
    python case-studies/azoth-feed-09/model/process_hmb.py --json     # rewrite hmb_results.json
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "hmb_results.json"

# ---------------------------------------------------------------- converged basis (basis_solve.json)
SMR_T_K = 1123.15
HTS_T_K = 623.15
LTS_T_K = 473.15
P_BAR = 25.0
P_KNOCKOUT_BAR = 31.0
T_KNOCKOUT_K = 313.15
FEED_BASE = 381.32       # mol/s, the rev-B basis run the island coefficients were fitted at
FEED_N = 386.58          # mol/s, 2.000 t/h at PSA 0.90 (azoth, basis_solve.json product_vs_feed)
SCALE = FEED_N / FEED_BASE              # 1.013794
PSA_RECOVERY = 0.90
H2_BASIS_T_PER_H = 2.0

# the converged closure: demand = budget at this total gas rate (basis_solve.json closure.root_mw)
TOTAL_NG_MW = 111.30     # MW LHV, 8.244 t/h
PROCESS_NG_MW = 75.0 * SCALE            # 76.035 MW, 5.632 t/h reformer feed
FUEL_NG_MW = TOTAL_NG_MW - PROCESS_NG_MW   # 35.265 MW, 2.612 t/h external fuel NG

# Molar masses, g/mol
M = {"methane": 16.043, "water": 18.015, "CO": 28.010, "CO2": 44.010, "hydrogen": 2.016}
# Molar lower heating values, kJ/mol (ISO 6976 / GPSA -- no azoth id; ASSUMPTION A5)
LHV = {"methane": 802.6, "CO": 283.0, "hydrogen": 241.8}
NG_LHV_KJ_PER_KG = 48600.0

SPECIES5 = ["methane", "water", "CO", "CO2", "hydrogen"]
SPECIES_WGS = ["water", "CO", "CO2", "hydrogen"]

GIBBS = "process.gibbs_reactor"

# ---------------------------------------------------------------- reformer island (A-24, A-26)
CP_FEED = 35.5           # J/mol/K, mean 298-823 K          ASSUMPTION A-24
CP_PROD = 34.4           # J/mol/K, mean 1123-623 K          ASSUMPTION A-24
CP_FLUE = 30.6           # J/mol/K near the stack (423-573 K) ASSUMPTION A-24
# IAPWS-IF97 saturation enthalpies, kJ/kg (ASSUMPTION A-26; eos.water_phase ports IF97)
H_STEAM_25_BAR = 2802.3  # saturated vapour at 25 bara (Tsat 497.1 K)
H_BFW_105_C = 440.2      # BFW at 105 C
H_STEAM_2P5_BAR = 2716.4  # saturated vapour at 2.5 bara (Tsat 400.6 K)
H_COND_2P5_BAR = 535.4   # saturated liquid at 2.5 bara, h_fg = 2181.0 kJ/kg

PROCESS_DUTY_MW = 29.578              # feed 298.15 K -> products 1123.15 K at 381.32 mol/s
#                                     # azoth process.heater (products 1 bar 400 -> 1123.15 K,
#                                     # 13.454 MW) + hand reaction/small terms; scaled by SCALE
E103_AZOTH_MW = 4.0240                # process.heater, 540.0833 mol/s, 1123.15 -> 923.15 K
E101_AZOTH_MW = 5.6999                # process.heater, 540.0833 mol/s, 923.15 -> 623.15 K
REACTION_STEAM_T_PER_H = 18.55 * SCALE  # 18.80 t/h at 386.58 mol/s (S/C 3.0)
REACTION_STEAM_MW = 12.170 * SCALE      # 18.80 t/h x (2802.3-440.2) kJ/kg = 12.338 MW
TUBE_INLET_K = 823.15                 # 550 C, rev B (the frozen basis had 400 C, 673.15 K)
MIXER_OUT_K = 500.0                   # mixed NG + 25 bara 300 C steam, adiabatic mix (A-27)
E103_HOT_OUT_K = 923.15               # 650 C, effluent leaving the feed/effluent exchanger
ETA_FIRED = 0.90                      # rev B fired efficiency (A-28; frozen A-08 was 0.80)
FLUE_MOL_PER_S = 707.4                # wet flue at 48.286 MW fuel (hmb flue_gas, 100 MW basis)
FLUE_HEAT_1273_423_MW = 20.919        # azoth process.heater, 1273.15 -> 423.15 K, 707.4 mol/s
FLUE_REF_FUEL_MW = 48.286             # the fired duty that flue-heat value belongs to
LP_COIL_BASE_MW = 17.831              # 28.2 t/h of 2.5 bara steam, the 100 MW sizing coil
LP_STEAM_T_PER_H = 28.2 * (TOTAL_NG_MW / 100.0)   # 31.39 t/h at 111.30 MW
AMINE_SPECIFIC_GJ_PER_T = 3.0
AMINE_RANGE_GJ_PER_T = (2.5, 3.0, 4.0)
CO2_COMPRESSION_MW = 1.794            # azoth process.compressor x4 at 127.345 mol/s (1.7939)
H2_COMPRESSION_MW = 0.870 * SCALE     # 0.882; core_h2_results gives 0.852 x SCALE
BOP_MW = 1.000                        # A-19


# ---------------------------------------------------------------- azoth bridge
def run(calc_id: str, inputs: dict) -> dict:
    """Run one azoth calculation through the harness bridge and return its outputs."""
    cmd = [sys.executable, "-m", "azoth.harness", "run", calc_id,
           "--inputs-json", json.dumps(inputs)]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"{calc_id} failed (rc={proc.returncode}):\n{proc.stderr}")
    text = proc.stdout
    start, end = text.find("{"), text.rfind("}")
    if start < 0 or end < 0:
        raise RuntimeError(f"{calc_id} returned no JSON envelope:\n{text}")
    env = json.loads(text[start:end + 1])
    out = env.get("outputs", env.get("result", env))
    if "error" in env:
        raise RuntimeError(f"{calc_id} reported an error: {env['error']}")
    return out


def mag(value):
    """azoth returns dimensioned outputs as {"magnitude": x, "unit": u}."""
    if isinstance(value, dict) and "magnitude" in value:
        return float(value["magnitude"])
    return value


def gibbs_stage(feed_n, feed_z, t_k, components, p_bar=P_BAR):
    out = run(GIBBS, {
        "components": components,
        "feed_n": feed_n,
        "feed_z": feed_z,
        "feed_p": p_bar * 1.0e5,
        "feed_t": t_k,
        "energy_mode": "isothermal",
        "damping_composition": 0.05,
        "max_iterations": 5000,
        "convergence_tolerance": 1.0e-3,
        "min_iterations": 100,
    })
    z = [float(v) for v in out["product_z"]]
    n = mag(out["product_n"])
    if not out.get("converged", True):
        raise RuntimeError(f"Gibbs stage at {t_k} K did not converge: {out.get('final_error')}")
    return {
        "n": n, "z": z, "components": components,
        "t": mag(out["product_t"]), "p": mag(out["product_p"]),
        "h": mag(out["product_h"]),
        "iterations": out.get("iterations"),
        "final_error": out.get("final_error"),
        "converged": out.get("converged"),
        "element_balance_difference": [mag(v) for v in out.get("element_balance_difference", [])],
        "warnings": out.get("warnings", []),
        "verification": out.get("verification"),
    }


# ---------------------------------------------------------------- the flowsheet
def smr():
    return gibbs_stage(FEED_N, [0.25, 0.75, 0.0, 0.0, 0.0], SMR_T_K, SPECIES5)


def wgs(stage, t_k):
    """One WGS stage: the four WGS species from `stage`, normalised, methane set aside."""
    ic = stage["components"].index("methane") if "methane" in stage["components"] else None
    keep = [(c, z) for i, (c, z) in enumerate(zip(stage["components"], stage["z"])) if i != ic]
    methane = stage.get("methane_inert", 0.0)
    if ic is not None:
        methane += stage["n"] * stage["z"][ic]
    total = sum(z for _, z in keep)
    feed_n = stage["n"] * total
    comps = [c for c, _ in keep]
    z = [z / total for _, z in keep]
    if abs(sum(z) - 1.0) > 1.0e-9:
        raise RuntimeError(f"normalised WGS feed z sums to {sum(z)!r}")
    out = gibbs_stage(feed_n, z, t_k, comps)
    out["methane_inert"] = methane
    out["n_with_methane"] = out["n"] + methane
    return out


def knockout(stage):
    ic = stage["components"].index("methane") if "methane" in stage["components"] else None
    flows = {}
    for c in SPECIES5:
        flows[c] = stage["methane_inert"] if c == "methane" else 0.0
    for c, z in zip(stage["components"], stage["z"]):
        if c != "methane":
            flows[c] = stage["n"] * z
    total = sum(flows.values())
    z = [flows[c] / total for c in SPECIES5]
    out = run("eos.pt_flash", {
        "components": SPECIES5,
        "P": P_KNOCKOUT_BAR * 1.0e5,
        "T": T_KNOCKOUT_K,
        "z": z,
    })
    vf = float(out["vapour_fraction"])
    y = {c: float(v) for c, v in zip(SPECIES5, out["y"])}
    x = {c: float(v) for c, v in zip(SPECIES5, out["x"])}
    return {
        "feed_n": total, "feed_z": z, "vapour_fraction": vf,
        "n_vapour": total * vf, "n_liquid": total * (1.0 - vf),
        "y": y, "x": x,
        "phase": out.get("phase"), "iterations": out.get("iterations"),
        "residual": out.get("residual"), "warnings": out.get("warnings", []),
        "verification": out.get("verification"),
    }


# ---------------------------------------------------------------- arithmetic
def t_per_h(mol_per_s, species):
    """mol/s -> t/h: M is g/mol, so the factor is 3.6e-3 (NOT 3.6e-6 and NOT 3.6e-3 to kg/s)."""
    return mol_per_s * M[species] * 3.6e-3


def lhv_mw(flows_mol_per_s):
    return sum(flows_mol_per_s[c] * LHV[c] for c in LHV) / 1000.0   # kJ/s -> MW


def amine_split(dry):
    """Syngas amine ahead of the PSA: it takes the CO2, so the tail gas is CO2-free."""
    treated = {c: dry["y"][c] * dry["n_vapour"] for c in SPECIES5}
    co2_removed = treated["CO2"]
    treated["CO2"] = 0.0
    treated_n = sum(treated.values())
    return treated, treated_n, co2_removed


def split_psa(treated, treated_n, recovery=PSA_RECOVERY):
    product = recovery * treated["hydrogen"]
    tail_flows = dict(treated)
    tail_flows["hydrogen"] -= product
    tail_n = sum(tail_flows.values())
    tail_z = {c: tail_flows[c] / tail_n for c in SPECIES5}
    return product, tail_n, tail_flows, tail_z


def flue_gas(tail_flows, ng_mol_per_s, o2_target=0.03):
    """Stoichiometric combustion at a dry O2 target; returns the flue inventory."""
    ng_o2 = ng_mol_per_s * 2.073          # NG O2 demand per mol (94% CH4 ... 0.4% N2)
    ng_co2 = ng_mol_per_s * 1.058          # all NG carbon leaves as CO2, not just its 0.6% CO2
    ng_h2o = ng_mol_per_s * 2.084
    o2_stoich = (tail_flows["hydrogen"] * 0.5 + tail_flows["CO"] * 0.5
                 + tail_flows["methane"] * 2.0 + ng_o2)
    co2 = tail_flows["CO2"] + tail_flows["CO"] + tail_flows["methane"] + ng_co2
    h2o = tail_flows["hydrogen"] + 2.0 * tail_flows["methane"] + tail_flows["water"] + ng_h2o
    excess = o2_stoich * 0.2
    for _ in range(200):
        o2_sup = o2_stoich + excess
        n2 = 3.7619 * o2_sup
        dry = n2 + excess + co2
        new = o2_target * dry
        if abs(new - excess) < 1.0e-9:
            break
        excess = new
    air = o2_sup / 0.21
    return {
        "o2_stoich": o2_stoich, "o2_supplied": o2_sup, "excess_air": o2_sup / o2_stoich - 1.0,
        "air": air, "air_t_per_h": air * 28.85 * 3.6e-3,
        "n2": n2, "co2": co2, "h2o": h2o,
        "dry": n2 + excess + co2,
        "wet": n2 + excess + co2 + h2o,
        "y_co2_dry": co2 / (n2 + excess + co2),
        "y_co2_wet": co2 / (n2 + excess + co2 + h2o),
        "p_co2_dry_kpa": co2 / (n2 + excess + co2) * 101.325,
        "p_co2_wet_kpa": co2 / (n2 + excess + co2 + h2o) * 101.325,
    }


# ---------------------------------------------------------------- the reformer island (HAZ-13, HAZ-53)
def reformer_island(total_co2_t_h, tail_lhv_mw):
    """Heat balance of R-101 + E-103 + E-101 + the convection section, and the fired duty.

    Reference: feed gas at 298.15 K / 25 bara -> products at 1123.15 K / 25 bara.  The process
    duty is 29.578 MW at 381.32 mol/s and scales with the feed (29.986 MW at 386.58 mol/s).

    The furnace absorbs four duties:
        Q_rad          tubes, = 29.986 - feed sensible to the 823.15 K tube inlet
        Q_conv_feed    E-106, feed from the E-103 outlet to the tube inlet
        Q_conv_steam   E-108, the reaction steam the effluent cannot raise
        Q_LP           E-107, the 28.2 t/h sizing coil scaled with the total gas rate (19.846 MW)
    and the fuel is Q_abs / eta, with eta = 0.90 (A-28: 150 C stack, 2 % casing, 2 % margin).

    E-103 (4.0240 MW) and E-101 (5.6999 MW) are the azoth process.heater results at the 2.0 t/h
    feed, not cp estimates: the effluent releases 9.724 MW between 1123.15 K and the 623.15 K HTS
    inlet, so E-101 raises 8.69 t/h of the 18.80 t/h reaction steam and E-108 raises 10.12 t/h.
    The LP coil is carried at the sizing case scaled with the gas rate (31.39 t/h, 19.846 MW),
    which is what basis_solve.py's closure does; the 3.0 GJ/t demand at 22.41 t/h of CO2 is
    18.678 MW of reboiler duty, i.e. 30.84 t/h and a 19.497 MW coil, so the island carries
    0.35 MW of coil conservatism on top of the 1.8 % sizing margin.
    """
    c_feed = FEED_N * CP_FEED / 1000.0                       # kW/K
    s_feed_298_823 = c_feed * (TUBE_INLET_K - 298.15) / 1000.0
    q_rad = PROCESS_DUTY_MW * SCALE - s_feed_298_823

    q_e103 = E103_AZOTH_MW                                    # process.heater
    feed_out_k = MIXER_OUT_K + q_e103 / c_feed * 1000.0
    q_e101 = E101_AZOTH_MW                                    # process.heater
    steam_e101_t_h = q_e101 / ((H_STEAM_25_BAR - H_BFW_105_C) / 1000.0) * 3.6
    q_conv_steam = REACTION_STEAM_MW - q_e101
    q_conv_feed = c_feed * (TUBE_INLET_K - feed_out_k) / 1000.0

    q_lp = LP_COIL_BASE_MW * (TOTAL_NG_MW / 100.0)            # sizing coil, scaled with the gas
    q_lp_demand = (total_co2_t_h * AMINE_SPECIFIC_GJ_PER_T / 3.6)        # MW reboiler at 3.0 GJ/t
    lp_coil_demand_mw = q_lp_demand * (H_STEAM_2P5_BAR - H_BFW_105_C) / (H_STEAM_2P5_BAR
                                                                        - H_COND_2P5_BAR)
    lp_steam_exact_t_h = q_lp_demand / ((H_STEAM_2P5_BAR - H_COND_2P5_BAR) / 1000.0) * 3.6

    q_abs = q_rad + q_conv_feed + q_conv_steam + q_lp
    q_fuel = q_abs / ETA_FIRED
    q_effluent = q_e103 + q_e101

    # flue check: does the convection section hold the three coils at a 150 C stack?
    flue_available = FLUE_HEAT_1273_423_MW * q_fuel / FLUE_REF_FUEL_MW
    conv_demand = q_conv_feed + q_conv_steam + q_lp
    conv_shortfall = conv_demand - flue_available

    consumers = {
        "reformer furnace (incl. LP steam coil)": q_fuel,
        "H2 compression (electric)": H2_COMPRESSION_MW,
        "CO2 compression (electric, azoth)": CO2_COMPRESSION_MW,
        "BFW / pumps / BOP (electric)": BOP_MW,
    }
    total = sum(consumers.values())
    gross_budget = FUEL_NG_MW + tail_lhv_mw
    return {
        "reference": "feed gas 298.15 K / 25 bara -> products 1123.15 K / 25 bara "
                     "(%.3f MW at %.2f mol/s)" % (PROCESS_DUTY_MW * SCALE, FEED_N),
        "cp_feed_j_per_mol_k": CP_FEED,
        "cp_products_j_per_mol_k": CP_PROD,
        "cp_flue_j_per_mol_k": CP_FLUE,
        "tube_inlet_k": TUBE_INLET_K,
        "mixer_outlet_k": MIXER_OUT_K,
        "feed_sensible_298_823_mw": round(s_feed_298_823, 3),
        "q_radiant_mw": round(q_rad, 3),
        "e103": {
            "duty_mw": round(q_e103, 3),
            "hot_in_k": SMR_T_K, "hot_out_k": E103_HOT_OUT_K,
            "cold_in_k": MIXER_OUT_K, "cold_out_k": round(feed_out_k, 2),
            "approach_k": round(E103_HOT_OUT_K - feed_out_k, 1),
            "calc_id": "process.heater (540.0833 mol/s, 1123.15 -> 923.15 K)",
        },
        "e101": {
            "duty_mw": round(q_e101, 3),
            "hot_in_k": E103_HOT_OUT_K, "hot_out_k": HTS_T_K,
            "steam_t_per_h": round(steam_e101_t_h, 2),
            "note": "the effluent releases %.3f MW between 1123.15 and 623.15 K, so E-101 raises "
                    "%.2f t/h of the %.2f t/h reaction steam" % (q_effluent, steam_e101_t_h,
                                                                 REACTION_STEAM_T_PER_H),
            "calc_id": "process.heater (540.0833 mol/s, 923.15 -> 623.15 K)",
        },
        "convection_feed_coil_mw": round(q_conv_feed, 3),
        "convection_steam_coil_mw": round(q_conv_steam, 3),
        "convection_steam_coil_t_per_h": round(q_conv_steam / ((H_STEAM_25_BAR - H_BFW_105_C)
                                                               / 1000.0) * 3.6, 2),
        "lp_steam_coil": {
            "duty_mw": round(q_lp, 3),
            "t_per_h": round(LP_STEAM_T_PER_H, 2),
            "pressure_bara": 2.5,
            "specific_enthalpy_kj_per_kg": H_STEAM_2P5_BAR - H_BFW_105_C,
            "demand_t_per_h_at_3_gj_per_t": round(lp_steam_exact_t_h, 2),
            "demand_mw_at_3_gj_per_t": round(q_lp_demand, 3),
            "demand_coil_mw_at_3_gj_per_t": round(lp_coil_demand_mw, 3),
            "note": "the island carries the sizing case scaled with the gas rate; the 3.0 GJ/t "
                    "demand is %.2f t/h and a %.3f MW coil, %.3f MW below the sizing coil"
                    % (lp_steam_exact_t_h, lp_coil_demand_mw, q_lp - lp_coil_demand_mw),
        },
        "effluent_recovered_mw": round(q_effluent, 3),
        "furnace_absorbed_mw": round(q_abs, 3),
        "fired_efficiency": ETA_FIRED,
        "fired_duty_mw": round(q_fuel, 3),
        "fired_duty_excl_lp_coil_mw": round((q_rad + q_conv_feed + q_conv_steam) / ETA_FIRED, 3),
        "flue_check": {
            "flue_heat_1273_423_mw": round(flue_available, 3),
            "convection_demand_mw": round(conv_demand, 3),
            "shortfall_mw": round(conv_shortfall, 3),
            "note": "positive shortfall = the convection section cannot hold all three coils at a "
                    "150 C stack; it needs an auxiliary package boiler or a hotter stack "
                    "(%.2f t/h of LP steam)" % (conv_shortfall / ((H_STEAM_2P5_BAR - H_BFW_105_C)
                                                                 / 1000.0) * 3.6),
        },
        "consumers_mw": {k: round(v, 3) for k, v in consumers.items()},
        "total_demand_mw": round(total, 3),
        "gross_budget_mw": round(gross_budget, 3),
        "fuel_ng_mw": round(FUEL_NG_MW, 3),
        "tail_gas_lhv_mw": round(tail_lhv_mw, 3),
        "margin_mw": null_round(gross_budget - total),
        "closure_root_mw": round(PROCESS_NG_MW + total - tail_lhv_mw, 3),
        "closure_root_vs_basis_mw": round(PROCESS_NG_MW + total - tail_lhv_mw - TOTAL_NG_MW, 3),
    }


def null_round(x, nd=3):
    """Round for reporting, but never print a signed zero: a residual inside the last digit
    of the reporting precision is a converged balance, not a margin."""
    return 0.0 if abs(x) < 0.5 * 10 ** -nd else round(x, nd)


def lp_steam_for(specific_gj_per_t, total_co2_t_h):
    """The LP coil at one amine specific duty: the demand coil and the steam it condenses.

    The island carries the sizing coil (the 28.2 t/h case scaled with the gas rate), so the
    same construction is used here: coil = LP_COIL_BASE_MW x (gj/3.0) x TOTAL_NG/100.
    """
    reboiler_mw = total_co2_t_h * specific_gj_per_t / 3.6
    coil_mw = LP_COIL_BASE_MW * (specific_gj_per_t / 3.0) * (TOTAL_NG_MW / 100.0)
    steam_t_h = reboiler_mw / ((H_STEAM_2P5_BAR - H_COND_2P5_BAR) / 1000.0) * 3.6
    return {"specific_gj_per_t": specific_gj_per_t, "reboiler_mw": round(reboiler_mw, 3),
            "coil_mw": round(coil_mw, 3), "steam_t_per_h": round(steam_t_h, 2)}


def closure_at(specific_gj_per_t, total_co2_t_h, island, tail_lhv_mw):
    """Re-run the closure at one amine specific duty (the LP coil changes, the rest does not)."""
    lp = lp_steam_for(specific_gj_per_t, total_co2_t_h)
    q_abs = (island["q_radiant_mw"] + island["convection_feed_coil_mw"]
             + island["convection_steam_coil_mw"] + lp["coil_mw"])
    q_fuel = q_abs / ETA_FIRED
    total = q_fuel + H2_COMPRESSION_MW + CO2_COMPRESSION_MW + BOP_MW
    return {"specific_gj_per_t": specific_gj_per_t, "lp_coil_mw": lp["coil_mw"],
            "lp_steam_t_per_h": lp["steam_t_per_h"], "fired_duty_mw": round(q_fuel, 3),
            "total_demand_mw": round(total, 3),
            "margin_mw": null_round(FUEL_NG_MW + tail_lhv_mw - total)}


def psa_band(h2_mol_s, tail_ch4_mol_s, tail_co_mol_s, tail_carbon_t_h, ng_co2_per_mw_t_h,
             gross_fired_mw):
    """Product, tail-gas LHV and flue load across the vendor recovery band (HAZ-38, HAZ-18)."""
    rows = []
    for r in (0.85, 0.90, 0.9124, 0.92):
        product = r * h2_mol_s
        tail_h2 = (1.0 - r) * h2_mol_s
        tail_lhv = (tail_h2 * LHV["hydrogen"] + tail_ch4_mol_s * LHV["methane"]
                    + tail_co_mol_s * LHV["CO"]) / 1000.0
        ng_fuel_mw = gross_fired_mw - tail_lhv
        ng_t_h = ng_fuel_mw * 3.6 / NG_LHV_KJ_PER_KG
        flue_t_h = tail_carbon_t_h + ng_fuel_mw * ng_co2_per_mw_t_h
        rows.append({
            "recovery": r,
            "product_t_per_h": round(t_per_h(product, "hydrogen"), 4),
            "deviation_vs_2_t_h": round(t_per_h(product, "hydrogen") / 2.0 - 1.0, 4),
            "tail_gas_lhv_mw": round(tail_lhv, 3),
            "fuel_ng_mw": round(ng_fuel_mw, 3),
            "fuel_ng_t_per_h": round(ng_t_h, 3),
            "flue_co2_t_per_h": round(flue_t_h, 3),
        })
    required = 2.0 / t_per_h(h2_mol_s, "hydrogen")
    return {"h2_to_psa_mol_per_s": round(h2_mol_s, 4),
            "product_at_100pct_t_per_h": round(t_per_h(h2_mol_s, "hydrogen"), 4),
            "recovery_required_for_2_t_h": round(required, 4),
            "guarantee_band_holding_2_t_h": [round(required, 4), 0.92],
            "rows": rows}


def flue_sensitivity(tail_ch4_mol_s, tail_co_mol_s, tail_h2_mol_s, base_carbon_t_h,
                     total_t_h, gross_fired_mw):
    """Flue CO2 and reboiler duty against the two drivers the HAZOP names (HAZ-18, HAZ-34)."""
    ng_co2_per_mw = 5.035 / 25.0          # 5.035 t/h of CO2 per 25 MW of NG fuel
    cases = {}
    # the +10 % methane slip: the carbon to the burners rises, but so does the tail-gas LHV,
    # so at a constant gross fired duty the NG makeup falls and the flue CO2 is unchanged.
    slip_carbon = (tail_ch4_mol_s * 1.1 + tail_co_mol_s) * 44.01 * 3.6e-3
    slip_tail_lhv = ((tail_ch4_mol_s * 1.1) * LHV["methane"] + tail_co_mol_s * LHV["CO"]
                     + tail_h2_mol_s * LHV["hydrogen"]) / 1000.0
    slip_flue = slip_carbon + (gross_fired_mw - slip_tail_lhv) * ng_co2_per_mw
    cases["methane_slip_plus_10pct"] = {
        "tail_carbon_t_per_h": round(slip_carbon, 3),
        "tail_gas_lhv_mw": round(slip_tail_lhv, 3),
        "flue_co2_t_per_h": round(slip_flue, 3),
        "note": "the extra slip is burnt as tail gas and displaces NG fuel; the flue load is "
                "unchanged at a constant gross fired duty",
    }
    # a fixed-NG case: if the fuel NG is held at its basis rate the gross falls and so does the flue
    cases["flue_at_fixed_ng"] = {
        "flue_co2_t_per_h": round(slip_carbon + FUEL_NG_MW * ng_co2_per_mw, 3),
        "gross_fired_mw": round(FUEL_NG_MW + slip_tail_lhv, 3),
    }
    out = {"base_flue_co2_t_per_h": round(base_carbon_t_h + FUEL_NG_MW * ng_co2_per_mw, 3),
           "carbon_balance_note": "the flue CO2 is set by the total carbon input and the syngas-"
                                  "amine removal, not by the methane slip: the slip moves carbon "
                                  "between the tail gas and the fuel NG, both of which are burnt",
           "cases": cases,
           "reboiler_mw_at_3_gj_per_t": round(total_t_h * 3.0 / 3.6, 3),
           "reboiler_mw_at_4_gj_per_t": round(total_t_h * 4.0 / 3.6, 3)}
    return out


def flue_amine(total_co2_t_h, syngas_t_h, flue_t_h, pco2_kpa_dry, overall_target=0.90):
    captured = overall_target * total_co2_t_h
    flue_removed = captured - syngas_t_h
    return {
        "flue_co2_t_per_h": round(flue_t_h, 3),
        "flue_co2_mol_per_s": round(flue_t_h / 44.01 / 3.6, 2),
        "pco2_kpa_dry": round(pco2_kpa_dry, 2),
        "flue_removal_fraction": round(flue_removed / flue_t_h, 4),
        "flue_removed_t_per_h": round(flue_removed, 3),
        "captured_t_per_h": round(captured, 3),
        "emitted_t_per_h": round(total_co2_t_h - captured, 3),
        "duty": {
            "flue_at_3.0": round(flue_t_h * 3.0 / 3.6, 3),
            "flue_at_4.0": round(flue_t_h * 4.0 / 3.6, 3),
            "total_at_3.0": round(total_co2_t_h * 3.0 / 3.6, 3),
            "total_at_4.0": round(total_co2_t_h * 4.0 / 3.6, 3),
            "total_at_2.5": round(total_co2_t_h * 2.5 / 3.6, 3),
        },
        "solvent_circulation": {
            "basis": "ASSUMPTION A-29: 30 wt% MEA, 4.96 kmol MEA/m3, rich/lean loading 0.45/0.25 "
                     "mol CO2/mol MEA, 1.2 design factor; no azoth amine id",
            "minimum_m3_per_h": round(flue_removed * 1000.0 / 44.01 / (0.20 * 4.96), 1),
            "design_m3_per_h": round(flue_removed * 1000.0 / 44.01 / (0.20 * 4.96) * 1.2, 1),
        },
    }


# ---------------------------------------------------------------- checks
def check_wgs_species_set(smr_out):
    bad = gibbs_stage(smr_out["n"], z_sum_one(smr_out["z"]), HTS_T_K, SPECIES5)
    ic = SPECIES5.index("methane")
    ch4_wrong = bad["n"] * bad["z"][ic]
    if ch4_wrong < 2.0 * smr_out["n"] * smr_out["z"][ic]:
        raise RuntimeError(
            "the five-species HTS stage did not methanate: the species-set argument in "
            f"hmb_results.json no longer holds (methane {ch4_wrong:.2f} mol/s)")
    return {"five_species_product_n": bad["n"], "five_species_methane": ch4_wrong}


def z_sum_one(z):
    """Carry a Gibbs composition so that it sums to exactly one.

    process.gibbs_reactor converges on composition to 1e-3, so its product_z can sum to
    1 - 1e-8; process.heater and process.heat_exchanger refuse a feed that is not normalised
    and will not renormalise it for you. The correction goes on the last component and is
    below the solver's own tolerance.
    """
    z = [float(v) for v in z]
    z[-1] = 1.0 - sum(z[:-1])
    return z


def azoth_crosscheck(smr_out):
    """The azoth calls that can replace the cp / steam-table estimates of the island balance."""
    xc = {}
    hot_n = smr_out["n"]
    hot_z = z_sum_one(smr_out["z"])
    # E-103: products 1123.15 -> 923.15 K against the feed at 500 K, hot outlet pinned
    try:
        hx = run("process.heat_exchanger", {
            "hot_components": SPECIES5,
            "hot_in_n": hot_n,
            "hot_in_z": hot_z,
            "hot_in_p": 2500000, "hot_in_t": 1123.15,
            "cold_components": ["methane", "water"], "cold_in_n": FEED_N,
            "cold_in_z": [0.25, 0.75], "cold_in_p": 2500000, "cold_in_t": MIXER_OUT_K,
            "hot_outlet_temperature": E103_HOT_OUT_K, "flow_arrangement": "counterflow",
        })
        xc["e103_process_heat_exchanger"] = {
            "calc_id": "process.heat_exchanger", "duty_mw": mag(hx["duty"]) / 1e6,
            "cold_out_t_k": mag(hx["cold_out_t"]), "verification": "partially_verified"}
    except Exception as exc:                                   # noqa: BLE001 - report, do not hide
        xc["e103_process_heat_exchanger"] = {"calc_id": "process.heat_exchanger", "error": str(exc)}
    # E-101 heat available: products 923.15 -> 623.15 K
    for key, t0, t1 in (("e101_products_923_623", 923.15, 623.15),
                        ("e103_products_1123_923", 1123.15, 923.15)):
        try:
            out = run("process.heater", {
                "components": SPECIES5, "inlet_n": hot_n,
                "inlet_z": hot_z,
                "inlet_p": 2500000, "inlet_t": t0, "outlet_temperature": t1})
            xc[key] = {"calc_id": "process.heater",
                       "duty_mw": abs(mag(out["outlet_duty"])) / 1e6,
                       "verification": "partially_verified"}
        except Exception as exc:                               # noqa: BLE001
            xc[key] = {"calc_id": "process.heater", "error": str(exc)}
    # flue gas enthalpy 1273.15 -> 423.15 K (the convection-section heat above a 150 C stack)
    try:
        out = run("process.heater", {
            "components": ["nitrogen", "oxygen", "CO2", "water"], "inlet_n": FLUE_MOL_PER_S,
            "inlet_z": [0.7139, 0.0243, 0.0738, 0.188], "inlet_p": 105000,
            "inlet_t": 1273.15, "outlet_temperature": 423.15})
        xc["flue_1273_423"] = {"calc_id": "process.heater",
                               "duty_mw": abs(mag(out["outlet_duty"])) / 1e6,
                               "verification": "partially_verified"}
    except Exception as exc:                                   # noqa: BLE001
        xc["flue_1273_423"] = {"calc_id": "process.heater", "error": str(exc)}
    # steam states (IAPWS-IF97 port)
    for key, p_pa, t_k in (("steam_25_bar", 2500000, 497.2), ("bfw_105_c", 2500000, 378.15),
                           ("steam_2p5_bar", 250000, 401.0), ("cond_2p5_bar", 250000, 400.0)):
        try:
            out = run("eos.water_phase", {"P": p_pa, "T": t_k})
            xc[key] = {"calc_id": "eos.water_phase", "h_kj_per_kg": mag(out["h"]) / 18.01528,
                       "verification": "partially_verified"}
        except Exception as exc:                               # noqa: BLE001
            xc[key] = {"calc_id": "eos.water_phase", "error": str(exc)}
    return xc


def main(write_json: bool) -> int:
    smr_out = smr()
    hts = wgs(smr_out, HTS_T_K)
    lts = wgs(hts, LTS_T_K)
    ko = knockout(lts)

    treated, treated_n, syngas_co2_mol = amine_split(ko)
    product_h2, tail_n, tail_flows, tail_z = split_psa(treated, treated_n)

    # ---------------------------------------------------------------- fuel (the converged basis)
    tail_lhv = lhv_mw(tail_flows)
    fuel_ng_mw = FUEL_NG_MW
    gross_mw = fuel_ng_mw + tail_lhv
    ng_kg_s = fuel_ng_mw * 1.0e3 / NG_LHV_KJ_PER_KG
    ng_mol_s = ng_kg_s * 1000.0 / 17.128
    ng_co2_t_h = t_per_h(ng_mol_s * 1.058, "CO2")
    process_ng_t_h = PROCESS_NG_MW * 1.0e3 / NG_LHV_KJ_PER_KG * 3.6

    # ---------------------------------------------------------------- carbon
    flue = flue_gas(tail_flows, ng_mol_s)
    syngas_co2_t_h = t_per_h(syngas_co2_mol, "CO2")
    tail_carbon_t_h = t_per_h(tail_flows["methane"] + tail_flows["CO"], "CO2")
    flue_co2_t_h = tail_carbon_t_h + ng_co2_t_h
    total_t_h = syngas_co2_t_h + flue_co2_t_h
    captured = 0.90 * total_t_h
    hydrogen_t_h = t_per_h(product_h2, "hydrogen")

    # ---------------------------------------------------------------- island and closure
    island = reformer_island(total_t_h, tail_lhv)
    closures = {str(gj): closure_at(gj, total_t_h, island, tail_lhv)
                for gj in AMINE_RANGE_GJ_PER_T}
    psa = psa_band(treated["hydrogen"], tail_flows["methane"], tail_flows["CO"],
                   tail_carbon_t_h, 5.035 / 25.0, gross_mw)
    amine = flue_amine(total_t_h, syngas_co2_t_h, flue_co2_t_h, flue["p_co2_dry_kpa"])

    plan = {
        "smr": smr_out, "hts": hts, "lts": lts, "knockout": ko,
        "product_h2_mol_s": product_h2, "product_h2_t_per_h": hydrogen_t_h,
        "amine": {"treated_n": treated_n, "co2_removed_mol_per_s": syngas_co2_mol},
        "tail": {"n": tail_n, "flows": tail_flows, "z": tail_z, "lhv_mw": tail_lhv,
                 "carbon_mol_per_s": tail_flows["methane"] + tail_flows["CO"],
                 "t_per_h": sum(t_per_h(v, c) for c, v in tail_flows.items())},
        # HAZ-21: 134.46 mol/s x 18.015 g/mol x 3.6e-3 = 8.722 t/h. The 2.4222 in rev A was
        # kg/s mislabelled t/h; the t/h factor is 3.6, not 3.6e-3.
        "condensate_t_per_h": ko["n_liquid"] * M["water"] * 3.6e-3,
        "dry_gas_t_per_h": sum(t_per_h(ko["y"][c] * ko["n_vapour"], c) for c in SPECIES5),
        "fuel_split": {
            "total_ng_mw": TOTAL_NG_MW,
            "process_ng_mw": PROCESS_NG_MW,
            "tail_gas_credit_mw": tail_lhv,
            "gross_fired_plus_utility_mw": gross_mw,
            "fuel_ng_mw": fuel_ng_mw,
            "fuel_ng_kg_per_h": ng_kg_s * 3600.0,
            "fuel_ng_t_per_h": ng_kg_s * 3.6,
            "fuel_ng_co2_t_per_h": ng_co2_t_h,
            "process_ng_t_per_h": process_ng_t_h,
            "total_ng_t_per_h": process_ng_t_h + ng_kg_s * 3.6,
        },
        "flue": flue,
        "co2": {"syngas_t_per_h": syngas_co2_t_h, "tail_carbon_t_per_h": tail_carbon_t_h,
                "flue_t_per_h": flue_co2_t_h, "total_t_per_h": total_t_h,
                "captured_t_per_h": captured, "emitted_t_per_h": total_t_h - captured,
                "captured_per_t_h2": captured / hydrogen_t_h,
                "emitted_per_t_per_h2": (total_t_h - captured) / hydrogen_t_h},
        "amine_duty": amine,
        "reformer_island": island,
        "closure_by_amine_duty": closures,
        "psa_recovery_band": psa,
        "flue_sensitivity": flue_sensitivity(tail_flows["methane"], tail_flows["CO"],
                                             tail_flows["hydrogen"], tail_carbon_t_h,
                                             total_t_h, gross_mw),
        "energy_closure": {
            "compression_mw": H2_COMPRESSION_MW + CO2_COMPRESSION_MW,
            "compression_basis": "H2 %.3f MW (0.870 x the feed ratio; core_h2_results 0.852) + CO2 "
                                 "%.3f MW (process.compressor x4 at 127.345 mol/s, 0.320 MJ/kg). "
                                 "ONE CO2 value: the 1.815 MW single-stage estimate and the 3.50 MW "
                                 "vendor bracket stay withdrawn."
                                 % (H2_COMPRESSION_MW, CO2_COMPRESSION_MW),
            "statement": "rev C: the basis is the converged root of basis_solve.json, %.2f MW total "
                         "NG. The fired duty is the island balance (radiant %.3f + E-106 %.3f + "
                         "E-108 %.3f + E-107 %.3f = %.3f MW absorbed) at eta 0.90 = %.3f MW; with "
                         "%.3f (H2) + %.3f (CO2) + %.3f (BOP) the demand is %.3f MW against a %.3f "
                         "MW gross budget (%.3f fuel NG + %.3f tail gas): margin %.3f MW. The "
                         "model's own closure root is %.3f MW total NG, %.3f MW from the basis."
                         % (TOTAL_NG_MW, island["q_radiant_mw"],
                            island["convection_feed_coil_mw"], island["convection_steam_coil_mw"],
                            island["lp_steam_coil"]["duty_mw"], island["furnace_absorbed_mw"],
                            island["fired_duty_mw"], H2_COMPRESSION_MW, CO2_COMPRESSION_MW, BOP_MW,
                            island["total_demand_mw"], island["gross_budget_mw"],
                            island["fuel_ng_mw"], island["tail_gas_lhv_mw"], island["margin_mw"],
                            island["closure_root_mw"], island["closure_root_vs_basis_mw"]),
        },
    }

    nb = {"smr_total": 532.692, "hts_CO": 7.492, "hts_CO2": 68.211,
          "lts_CO": 0.823, "lts_CO2": 74.880, "lts_hydrogen": 301.984,
          "product_t_per_h": 1.973}
    # the notebook 09 targets are at the 381.32 mol/s basis feed; divide by SCALE so the
    # comparison stays a homogeneity check rather than a 1.4 % feed artefact
    plan["reconciliation"] = {
        "note": "notebook 09 (381.32 mol/s) targets against this run divided by SCALE, so the "
                "percentages test the chemistry, not the 1.4 % larger feed",
        "smr_total_pct": 100.0 * (smr_out["n"] / SCALE / nb["smr_total"] - 1.0),
        "hts_CO_pct": 100.0 * (hts["n"] * hts["z"][1] / SCALE / nb["hts_CO"] - 1.0),
        "hts_CO2_pct": 100.0 * (hts["n"] * hts["z"][2] / SCALE / nb["hts_CO2"] - 1.0),
        "lts_CO_pct": 100.0 * (lts["n"] * lts["z"][1] / SCALE / nb["lts_CO"] - 1.0),
        "lts_CO2_pct": 100.0 * (lts["n"] * lts["z"][2] / SCALE / nb["lts_CO2"] - 1.0),
        "lts_hydrogen_pct": 100.0 * (lts["n"] * lts["z"][3] / SCALE / nb["lts_hydrogen"] - 1.0),
        "product_t_per_h_pct": 100.0 * (hydrogen_t_h / SCALE / nb["product_t_per_h"] - 1.0),
        "co_conversion": (smr_out["n"] * smr_out["z"][2] - lts["n"] * lts["z"][1])
                          / (smr_out["n"] * smr_out["z"][2]),
    }

    if write_json:
        plan["wgs_species_check"] = check_wgs_species_set(smr_out)
        plan["azoth_crosscheck"] = azoth_crosscheck(smr_out)

    print(f"SMR   {smr_out['n']:9.3f} mol/s  T={smr_out['t']:.2f} K  it={smr_out['iterations']}")
    print(f"HTS   {hts['n']:9.3f} mol/s  CO={hts['n']*hts['z'][1]:7.3f}  "
          f"CO2={hts['n']*hts['z'][2]:7.3f}")
    print(f"LTS   {lts['n']:9.3f} mol/s  CO={lts['n']*lts['z'][1]:7.3f}  "
          f"CO2={lts['n']*lts['z'][2]:7.3f}")
    print(f"KO    vapour fraction {ko['vapour_fraction']:.6f}, "
          f"condensate {plan['condensate_t_per_h']:.3f} t/h")
    print(f"H2    product {plan['product_h2_t_per_h']:.4f} t/h "
          f"({100*(plan['product_h2_t_per_h']/H2_BASIS_T_PER_H-1):+.2f}% vs the 2.0 t/h basis)")
    print(f"TAIL  {tail_n:.3f} mol/s, LHV {tail_lhv:.3f} MW, "
          f"{plan['tail']['t_per_h']:.3f} t/h, carbon "
          f"{plan['tail']['carbon_mol_per_s']:.3f} mol C/s")
    print(f"FUEL  {fuel_ng_mw:.3f} MW external NG + {tail_lhv:.3f} MW tail gas = gross "
          f"{gross_mw:.3f} MW; fuel NG {ng_kg_s*3.6:.3f} t/h + process {process_ng_t_h:.3f} t/h "
          f"= {process_ng_t_h + ng_kg_s*3.6:.3f} t/h of {TOTAL_NG_MW:.2f} MW")
    print(f"CO2   syngas {syngas_co2_t_h:.3f} + flue {flue_co2_t_h:.3f} "
          f"= {total_t_h:.3f} t/h; captured {captured:.3f}, emitted {total_t_h-captured:.3f}")
    print(f"FLUE  air {flue['air']*28.85*3.6e-3:.1f} t/h, dry {flue['dry']:.1f} mol/s, "
          f"p_CO2 {flue['p_co2_dry_kpa']:.2f} kPa dry / {flue['p_co2_wet_kpa']:.2f} wet")
    print(f"ISLAND E-103 {island['e103']['duty_mw']:.3f} MW (feed to "
          f"{island['e103']['cold_out_k']:.1f} K), E-101 {island['e101']['duty_mw']:.3f} MW "
          f"({island['e101']['steam_t_per_h']:.2f} t/h), conv feed "
          f"{island['convection_feed_coil_mw']:.3f}, conv steam "
          f"{island['convection_steam_coil_mw']:.3f}, LP {island['lp_steam_coil']['duty_mw']:.3f}")
    print(f"FIRE  absorbed {island['furnace_absorbed_mw']:.3f} / eta {ETA_FIRED} = "
          f"{island['fired_duty_mw']:.3f} MW; total {island['total_demand_mw']:.3f} MW vs "
          f"{island['gross_budget_mw']:.3f} -> margin {island['margin_mw']:+.3f} MW")
    print(f"PSA   {psa['recovery_required_for_2_t_h']:.4f} recovery holds 2.0 t/h; "
          f"0.85 -> {psa['rows'][0]['product_t_per_h']:.4f}, 0.92 -> "
          f"{psa['rows'][-1]['product_t_per_h']:.4f} t/h")
    print(f"AMINE flue {amine['flue_co2_t_per_h']:.3f} t/h at {amine['pco2_kpa_dry']:.2f} kPa, "
          f"{100*amine['flue_removal_fraction']:.1f}% removal -> {amine['flue_removed_t_per_h']:.3f} t/h; "
          f"duty {amine['duty']['total_at_3.0']:.3f} MW at 3.0 / "
          f"{amine['duty']['total_at_4.0']:.3f} MW at 4.0")

    if write_json:
        existing = json.loads(RESULTS.read_text()) if RESULTS.exists() else {}
        existing["computed"] = plan
        existing["computed_note"] = (
            "Written by process_hmb.py. The 'claims' block above is the reviewed reading of "
            "these numbers; this block is the raw recomputation.")
        RESULTS.write_text(json.dumps(existing, indent=2) + "\n")
        print(f"\nwrote {RESULTS}")
    return 0


if __name__ == "__main__":
    sys.exit(main("--json" in sys.argv))
