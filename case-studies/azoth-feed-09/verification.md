# AZ-FEED-09 calculation verification log

Rev B · 9 December 2026 · every row names the calc id, its verification rung, the script that
reproduces it and what was checked. `partially_verified` is a screening rung: none of these numbers
is a standalone design deliverable.

## How to reproduce

From `case-studies/azoth-feed-09/`, in the repository virtual environment:

```bash
../../.venv/bin/python model/process_hmb.py        # heat and material balance (prints and writes JSON)
../../.venv/bin/python model/basis_solve.py        # the Rev B basis solve (add --json to rewrite its computed block)
../../.venv/bin/python model/process_equipment.py  # sizing, CO2 train, utilities
../../.venv/bin/python model/core_h2.py --write    # H2 states, compression, line, inventory
../../.venv/bin/python model/safety_relief.py      # relief loads and PSV areas
../../.venv/bin/python model/safety_consequence.py # dispersion and jet fire (screening)
../../.venv/bin/python model/pvt_co2_export.py     # CO2 export line and storage screen
../../.venv/bin/python model/field_cost.py         # cost, schedule, ATR screen
```

## Open verification actions (reviewer R-09)

`model/process_hmb.py` was executed by the planner and its printed balance agrees with
`hmb_results.json` on every headline (532.735 / 1.9727 / 23.285 / 48.285 / 20.138 / 18.124 / 2.014).
`core_h2.py`, `field_cost.py`, `pvt_co2_export.py`, `safety_*.py` and `process_equipment.py` were
**not** executed in their authoring sessions (the guard refused the interpreter there), so their
JSON was the transcribed `azoth_calc` evidence.

**V-01 closed, 9 December 2026.** All eight scripts (the seven model scripts and `basis_solve.py`)
were re-run from the case-study directory in the repository venv; every exit code was 0, and all
nine `model/*.json` files are byte-identical to the closed-out files. The workbook, the drawings
and the report were then rebuilt from those JSONs and the Rev B markdown. The reviewer's 2.5 bara
PSV set against a 1.7–1.9 bara operating pressure (A2 would give ≈2.1) remains a HAZOP action, not
a design value.

## Reproducibility defects found and fixed during assembly

| # | Symptom | Evidence | Diagnosis | Fix |
|---|---|---|---|---|
| F1 | The committed script printed a tail gas of 31.9 mol/s with 7.5 MW LHV while its JSON claimed 51.6 mol/s and 23.3 MW | `process_hmb.py` run of 09 Dec 15:25 | the four-species WGS subset dropped the inert methane at the second shift stage, so the tail-gas carbon vanished | methane carried forward in `wgs()`; script and JSON now both give 51.573 mol/s / 23.285 MW |
| F2 | Flue pCO₂ printed as 3.9 kPa and then 9.2 kPa | same run | the flue stoichiometry used the NG's own 0.6 % CO₂ instead of its full 1.058 mol C/mol | `ng_co2` set to the carbon flow; pCO₂ 9.21 kPa dry is the value in the report |
| F3 | Notebook 09 fed azoth 30/70 bar for the H₂ compressor (barg labelled as bar) | core_h2 stage-ratio sweep | 1-bar basis error; the true optimum is 46.9 bara, not 45.8 | reported; 0.85 MW used, 0.87 MW notebook value retained as the cross-check |

## Claim verification table

| Claim | Value | Calc id | Verification | Warnings / skipped checks | Script |
|---|---|---|---|---|---|
| Reformer equilibrium | 532.735 mol/s | `process.gibbs_reactor` | partially_verified | 8 range checks skipped (boilerplate); element balance ≤1.7e-11 mol/s | process_hmb.py |
| HTS / LTS | 513.113 / 513.114 mol/s | `process.gibbs_reactor` | partially_verified | 8 skipped; four-species subset required (F1) | process_hmb.py |
| Knockout | vf 0.7476, 8.72 t/h condensate | `eos.pt_flash` | partially_verified | none | process_hmb.py |
| H₂ state at 71 bar / 40 °C | Z 1.04084, 5.281 kg/m³, 1405.9 m/s | `eos.gerg2008_eos_phase` | partially_verified | Leachman agrees to 0.011 % on Z | core_h2.py |
| H₂ compression | 0.8523 MW, 432 kWh/t | `eos.gerg2008_ps_flash` + `ph_flash` | partially_verified | cubic cross-check −1.06 % | core_h2.py |
| H₂ line 4 in | 12.81 m/s, 35.7 kPa/500 m | `darcy_weisbach` | source_needed | chained hydraulics ids; not a design value | core_h2.py |
| CO₂ compression | 1.611 MW, 4 stages | `process.compressor` | partially_verified | 2 range checks skipped per stage; PR cubic | process_equipment.py |
| CO₂ density | 806.4 kg/m³, Z 0.2637 | `eos.co2_srk_density` | partially_verified | reference model no root at 30 °C | pvt_co2_export.py |
| CO₂ line | 2.33 bar / 200 km, 108.67 bara wellhead | `darcy_weisbach` | source_needed | length and seabed temperature are assumptions | pvt_co2_export.py |
| Relief, V-302 | 6.68 kg/s two-phase | `process.blocked_outlet_relief` | partially_verified | two-phase k 260 574 is not a gas kappa — do not use API 520 gas | safety_relief.py |
| PSV areas | M 3.60, E 0.196, K 1.838 in² | `process.psv_sizing` | partially_verified | 10 range checks skipped | safety_relief.py |
| H₂ dispersion | 31.86 m to LFL | `process.gas_dispersion` | partially_verified | **screening**; no buoyancy term | safety_consequence.py |
| Jet fire | 5.40 m to 4.73 kW/m² | `process.jet_fire` | partially_verified | **screening**; radiation is not the H₂ design parameter | safety_consequence.py |
| CAPEX | 360.86 MUSD | `process.topsides_facility_cost` + the HAZOP delta | partially_verified | 4 quality flags; class 4; priced on the 100 MW equipment set | field_cost.py |
| OPEX | 39.6 MUSD/y | assembled on azoth compressor duties | screening | prices are assumptions; gas line re-based to 111.30 MW | field_cost.py |
| Basis solve: total gas | 111.30 MW / 8.24 t/h | root of demand = budget on the island above | derived | margin 0.00 at 3.0 GJ/t; 106.8–121.5 MW over 2.5–4.0 GJ/t; 108.2 MW if power is imported | basis_solve.py |
| Basis solve: H₂ product | 2.000 t/h | `process.gibbs_reactor` at 386.58 mol/s + PSA 0.90 | partially_verified | 8 range checks skipped (boilerplate); product linear in feed to 0.01 % over three rates | basis_solve.py |
| Basis solve: fired duty | 55.20 MW | island balance with `process.heater` E-103 4.024 / E-101 5.700 MW | partially_verified | mean-cp island; the pure cp reading gives 111.9 MW (+0.5 %) | basis_solve.py |
| Basis solve: CO₂ | 22.42 / 20.18 / 2.24 t/h | syngas 12.03 (azoth) + flue 10.39 (carbon balance) | derived | 90 % on the produced total; pCO₂ not recomputed at the new fuel rate (O-6) | basis_solve.py |

## Basis checks

| Check | Verdict | Evidence |
|---|---|---|
| Composition | pass | NG fractions sum to 1.000; M 17.128 kg/kmol; C 1.058 mol/mol; the Gibbs stage returns the same z at 381.32, 386.58 and 400 mol/s |
| Consistency | pass | carbon 20.138 t/h = 11.864 syngas + 8.274 flue; captured 18.124 + emitted 2.014 (100 MW basis) |
| Consistency, Rev B | pass | 22.418 t/h = 12.031 syngas + 10.387 flue; captured 20.176 + emitted 2.242; demand 58.872 = budget 58.872 MW at 111.30 MW |
| Flow / diameter / pressure drop (CO₂ line) | pass | 18.12 t/h, 8 in ID 0.2032 m, 2.33 bar over 200 km, wellhead 108.67 bara |
| Gauge/absolute | pass | 70 barg = 71 bar, 110 barg = 111 bar, 30 barg = 31 bar throughout |

## V-302 carried open with no orifice

The governing relief case (blocked outlet on the syngas absorber, 6.681 kg/s two-phase at 37.41 bara and
313.15 K) **has no orifice and is carried open**. The API 520 gas equation does not apply: the stream is
25 % liquid by mass (vapour fraction 0.748), and `process.blocked_outlet_relief` publishes a two-phase
isentropic exponent of 260 574 where a gas kappa belongs. No two-phase sizing method with provenance
exists in azoth at this commit — no omega (Leung) parameter, no HEM/HEE closure, no two-phase nozzle
discharge model — so the device is not sized rather than sized on an exponent that was invented to make
it close. The two routes that would close it are a knockout drum ahead of the PSV (V-306) or an
omega-method sizing on vendor or published data, reviewed before issue. The LP flare header load of
7.237 kg/s inherits the same status. Detail: `hazop/report.md` §14.2 and row HAZ-54.

## Known model limits (not defects)

1. `eos.co2_phase` has no root at 30 °C / 111 bar and returns a non-physical root at −15 °C; SRK is
   used at those states and the reference model at 20 °C.
2. `process.blocked_outlet_relief` publishes a two-phase isentropic exponent where the gas equation
   expects k; the V-302 relief is carried with no orifice by design.
3. `process.gas_dispersion` and `process.jet_fire` are generic screening models, not H₂ layout tools.
4. No azoth id exists for PSA, amine rate, combustion, steam tables, H₂ embrittlement, permeation,
   injectivity, fatigue or corrosion. Those claims are ASSUMPTION or VENDOR DATA and are labelled.
5. The four-species WGS subset is a model choice, not a library result; the five-species solve
   methanates and is rejected on physical grounds (a Ni-free shift bed does not methanate).
