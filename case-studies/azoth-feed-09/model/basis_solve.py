#!/usr/bin/env python3
"""AZ-FEED-09 basis solve: the total NG that holds 2.0 t/h H2 at 90 % capture.

This script is the reproducible half of `model/basis_solve.json`. It does NOT replace the
azoth calls; it re-runs the arithmetic on the numbers those calls returned and on the
rev-B island coefficients, so a reader can repeat the closure.

Run from this directory:

    ../../.venv/bin/python model/basis_solve.py            # print the table
    ../../.venv/bin/python model/basis_solve.py --json     # rewrite the "computed" block

The reviewed numbers live in the top-level blocks of basis_solve.json and are hand-authored;
`--json` only replaces the "computed" block, the same convention `process_hmb.py` uses.

Inputs (all from azoth or from the rev-B balance, no fitted constants):

    process.gibbs_reactor at 386.58 mol/s   product_n 540.0833, LTS H2 306.195 mol/s
    process.heater E-103, E-101             -4.0240 MW, -5.6999 MW at the 2.0 t/h feed
    hmb_results.reformer_island             q_rad 22.471 + E-106 0.709 + E-108 6.672 MW
                                            at 381.32 mol/s, eta 0.90, LP coil 17.831 MW
    hmb_results.fuel_balance                48.286 MW gross at 100 MW, tail gas 23.286 MW

Everything below is arithmetic on those.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "basis_solve.json"

# ---------------------------------------------------------------- the 2.0 t/h process feed
FEED_BASE = 381.32          # mol/s, the rev-B basis run (hmb_results.json)
FEED_2T = 386.58            # mol/s, 2.0 t/h at PSA 0.90 (azoth, this solve)
SCALE = FEED_2T / FEED_BASE

H2_LHV_MJ_PER_KG = 119.94   # 241.8 kJ/mol / 2.016 g/mol
NG_LHV_MJ_PER_KG = 48.6

# ---------------------------------------------------------------- rev-B island at 381.32 mol/s
Q_RAD_BASE = 22.471         # MW
E106_BASE = 0.709           # MW
E108_BASE = 6.672           # MW
LP_COIL_BASE = 17.831       # MW at 100 MW total NG, 3.0 GJ/t on 20.137 t/h CO2
CO2_BASE = 20.137           # t/h CO2 at 100 MW total NG
SYNGAS_CO2 = 12.031         # t/h, 75.919 mol/s from the LTS at the 2.0 t/h feed (azoth)
TAIL_CARBON_CO2 = 3.284     # t/h, 19.895 CH4 + 0.834 CO mol/s x 44.01 (azoth)
FUEL_CO2_PER_MW = 5.035 / 25.0   # t/h of CO2 per MW of external fuel NG (hmb)
TAIL_BASE = 23.286          # MW tail-gas LHV at 100 MW
FUEL_NG_BASE = 25.0         # MW external fuel NG at 100 MW
GROSS_BASE = 48.286         # MW = FUEL_NG_BASE + TAIL_BASE
H2_COMP_BASE = 0.870        # MW
CO2_COMP_BASE = 1.611       # MW, process.compressor x4
BOP_MW = 1.000
ETA = 0.90

# the two azoth process.heater duties replace the mean-cp estimates (3.665 and 5.498 MW):
E103_AZOTH = 4.0240         # MW at 540.0833 mol/s
E101_AZOTH = 5.6999         # MW at 540.0833 mol/s
REACTION_STEAM_MW = 12.170 * SCALE   # 18.55 t/h x 2276.2 kJ/kg, scaled


def island(feed_scale: float = SCALE, use_azoth_duties: bool = True) -> dict:
    """Furnace duties at a process feed, split LP-coil (per MW of total NG) and the rest."""
    q_rad = Q_RAD_BASE * feed_scale
    c_feed = FEED_BASE * feed_scale * 35.5 / 1000.0          # kW/K
    if use_azoth_duties:
        e103 = E103_AZOTH
        e101 = E101_AZOTH
        feed_out_k = 500.0 + e103 * 1000.0 / c_feed
        e106 = c_feed * (823.15 - feed_out_k) / 1000.0
        e108 = REACTION_STEAM_MW - e101
    else:                                                    # the rev-B mean-cp reading
        e106 = E106_BASE * feed_scale
        e108 = E108_BASE * feed_scale
        e103 = 3.665 * feed_scale
        e101 = 5.498 * feed_scale
    return {"q_rad": q_rad, "e106": e106, "e108": e108, "e103": e103, "e101": e101,
            "non_lp": q_rad + e106 + e108}


def closure(total_ng_mw: float, isl: dict, process_ng_mw: float, tail_mw: float,
            lp_coef: float, co2_comp_coef: float, h2_comp: float) -> dict:
    """demand(W) and budget(W) at one total NG; also the root of demand = budget."""
    fired = (isl["non_lp"] + lp_coef * total_ng_mw) / ETA
    demand = fired + h2_comp + BOP_MW + co2_comp_coef * total_ng_mw
    budget = total_ng_mw - process_ng_mw + tail_mw
    return {"fired": fired, "demand": demand, "budget": budget, "margin": budget - demand}


def solve(island_azoth: bool = True) -> dict:
    isl = island(use_azoth_duties=island_azoth)
    process_ng_mw = 75.0 * SCALE
    tail_mw = TAIL_BASE * SCALE
    lp_coef = LP_COIL_BASE / 100.0
    co2_comp_coef = CO2_COMP_BASE / 100.0
    h2_comp = H2_COMP_BASE * SCALE

    # demand = budget is linear in W, so one closed form and one interpolation agree
    num = (isl["non_lp"] / ETA + h2_comp + BOP_MW + process_ng_mw - tail_mw)
    den = 1.0 - lp_coef / ETA - co2_comp_coef
    root = num / den

    rows = []
    for w in (100.0, 105.0, 110.0, 115.0):
        r = closure(w, isl, process_ng_mw, tail_mw, lp_coef, co2_comp_coef, h2_comp)
        rows.append({"total_ng_mw": w, **r})
    # linear interpolation between the two rows that bracket the root
    below = max((r for r in rows if r["margin"] <= 0), key=lambda r: r["total_ng_mw"])
    above = min((r for r in rows if r["margin"] > 0), key=lambda r: r["total_ng_mw"])
    interp = below["total_ng_mw"] + (above["total_ng_mw"] - below["total_ng_mw"]) * (
        -below["margin"] / (above["margin"] - below["margin"]))

    conv = closure(root, isl, process_ng_mw, tail_mw, lp_coef, co2_comp_coef, h2_comp)
    fuel_ng_mw = root - process_ng_mw
    # CO2 by its own constituents: syngas amine (azoth, fixed at 2.0 t/h) + fuel NG carbon
    # + the tail-gas carbon the PSA leaves in the burners.
    co2_total = SYNGAS_CO2 + FUEL_CO2_PER_MW * fuel_ng_mw + TAIL_CARBON_CO2
    h2_t_h = 2.0
    return {"scale": SCALE, "island": isl, "rows": rows, "root_mw": root,
            "interp_mw": interp, "converged": {"total_ng_mw": root, "fired_mw": conv["fired"],
            "demand_mw": conv["demand"], "budget_mw": conv["budget"],
            "margin_mw": conv["margin"], "total_ng_t_per_h": root * 3.6 / NG_LHV_MJ_PER_KG,
            "process_ng_mw": process_ng_mw, "fuel_ng_mw": fuel_ng_mw},
            "co2": {"produced_t_per_h": co2_total, "captured_t_per_h": 0.9 * co2_total,
                    "emitted_t_per_h": 0.1 * co2_total},
            "amine": {"reboiler_mw": co2_total * 3.0 / 3.6,
                      "coil_mw": co2_total * 3.0 / 3.6 * 2276.2 / 2181.0},
            "efficiency": h2_t_h * H2_LHV_MJ_PER_KG / 3.6 / root}


def sensitivity() -> dict:
    out = {}
    for gj in (2.5, 3.0, 4.0):
        isl = island()
        process_ng_mw = 75.0 * SCALE
        tail_mw = TAIL_BASE * SCALE
        lp_coef = LP_COIL_BASE * (gj / 3.0) / 100.0
        num = (isl["non_lp"] / ETA + H2_COMP_BASE * SCALE + BOP_MW + process_ng_mw - tail_mw)
        den = 1.0 - lp_coef / ETA - CO2_COMP_BASE / 100.0
        out[str(gj)] = num / den
    return out


def alternative_100mw() -> dict:
    """Hold 100 MW total: how much process feed closes the balance?"""
    isl = island()
    process_ng_mw = 75.0 * SCALE
    tail_mw = TAIL_BASE * SCALE
    # at W = 100 the LP coil and CO2 compression are fixed; only the process feed moves
    non_lp_per_mw = isl["non_lp"] / process_ng_mw
    tail_per_mw = tail_mw / process_ng_mw
    num = 100.0 + 0.0
    # fired = non_lp_per_mw p / eta + LP/eta ; budget = 100 - p + tail_per_mw p
    den = 1.0 - tail_per_mw + non_lp_per_mw / ETA + H2_COMP_BASE / 75.0
    p = (100.0 + 0.0 - (LP_COIL_BASE / ETA) - BOP_MW - CO2_COMP_BASE) / den
    fired = (non_lp_per_mw * p + LP_COIL_BASE) / ETA
    h2 = 2.0 * p / process_ng_mw
    return {"process_ng_mw": p, "fired_mw": fired, "h2_t_per_h": h2,
            "budget_mw": 100.0 - p + tail_per_mw * p,
            "demand_mw": fired + H2_COMP_BASE * p / 75.0 + BOP_MW + CO2_COMP_BASE}


def main(write: bool) -> int:
    az = solve(True)
    cp = solve(False)
    alt = alternative_100mw()

    print(f"2.0 t/h feed            {FEED_2T:.2f} mol/s  (x{SCALE:.6f}), process NG "
          f"{75.0*SCALE:.3f} MW")
    print(f"island non-LP           {az['island']['non_lp']:.3f} MW  (q_rad "
          f"{az['island']['q_rad']:.3f} + E-106 {az['island']['e106']:.3f} + E-108 "
          f"{az['island']['e108']:.3f})")
    print(f"{'W MW':>8}{'fired':>9}{'demand':>9}{'budget':>9}{'margin':>9}")
    for r in az["rows"]:
        print(f"{r['total_ng_mw']:8.1f}{r['fired']:9.3f}{r['demand']:9.3f}"
              f"{r['budget']:9.3f}{r['margin']:+9.3f}")
    print(f"root (closed form)      {az['root_mw']:.3f} MW   interpolation "
          f"{az['interp_mw']:.3f} MW")
    c = az["converged"]
    print(f"converged               {c['total_ng_mw']:.3f} MW = {c['total_ng_t_per_h']:.3f} t/h; "
          f"fired {c['fired_mw']:.3f}; demand {c['demand_mw']:.3f} = budget {c['budget_mw']:.3f}")
    print(f"CO2                     {az['co2']['produced_t_per_h']:.3f} produced, "
          f"{az['co2']['captured_t_per_h']:.3f} captured, {az['co2']['emitted_t_per_h']:.3f} emitted")
    print(f"amine                   {az['amine']['reboiler_mw']:.3f} MW reboiler, "
          f"{az['amine']['coil_mw']:.3f} MW coil")
    print(f"LHV efficiency          {100*az['efficiency']:.2f} %")
    print(f"cp-island root          {cp['root_mw']:.3f} MW (cross-check, "
          f"{az['root_mw']-cp['root_mw']:+.2f})")
    print(f"amine sensitivity       " + ", ".join(f"{k} GJ/t -> {v:.2f} MW"
                                                 for k, v in sensitivity().items()))
    print(f"100 MW alternative      process {alt['process_ng_mw']:.3f} MW, fired "
          f"{alt['fired_mw']:.3f} MW, H2 {alt['h2_t_per_h']:.3f} t/h")

    if write:
        existing = json.loads(RESULTS.read_text())
        existing["computed"] = {
            "note": "Written by model/basis_solve.py --json. The reviewed blocks above are "
                    "the hand-authored reading of these numbers.",
            "scale": az["scale"],
            "island_non_lp_mw": round(az["island"]["non_lp"], 3),
            "rows": [{k: round(v, 3) for k, v in r.items()} for r in az["rows"]],
            "root_mw": round(az["root_mw"], 3),
            "interp_mw": round(az["interp_mw"], 3),
            "converged": {k: round(v, 3) for k, v in c.items()},
            "co2": {k: round(v, 3) for k, v in az["co2"].items()},
            "amine": {k: round(v, 3) for k, v in az["amine"].items()},
            "efficiency": round(az["efficiency"], 4),
            "cp_island_root_mw": round(cp["root_mw"], 3),
            "amine_sensitivity_mw": {k: round(v, 2) for k, v in sensitivity().items()},
            "alternative_100mw": {k: round(v, 3) for k, v in alt.items()},
        }
        RESULTS.write_text(json.dumps(existing, indent=2) + "\n")
        print(f"\nwrote the 'computed' block of {RESULTS.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main("--json" in sys.argv))
