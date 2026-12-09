# AZ-FEED-09 close-out record — Rev B

9 December 2026 · blue hydrogen FEED, St Fergus / Peterhead · screening/FEED, not for construction

This records what changed in the Rev B close-out, the basis that is now frozen, and every item still open.
It is the document to read before the package is quoted.

## 1. What changed

| # | Change | Files |
|---|---|---|
| 1 | **The basis is solved, not asserted.** 2.0 t/h at 90 % capture closes at 111.30 MW total natural gas (8.24 t/h), not 100 MW. Demand = budget = 58.87 MW, fired duty 55.20 MW, margin 0.00 at 3.0 GJ/t. Held at 100 MW the same model gives 1.795 t/h. | `model/basis_solve.json` (new), `model/basis_solve.py` (new) |
| 2 | **README and report rewritten to Rev B** with the converged basis. The withdrawn figures (339.3 MUSD, 48 weeks, a 27.1 MW reformer, a 37.0 MW fired duty, "closes with heat integration") are removed. | `README.md`, `report/AZ-FEED-09-Report.md` |
| 3 | **Every "Rev A" header normalised to Rev B** in the package documents, the worksheet meta and the drawing title blocks. | `hazop/basis.md`, `hazop/report.md`, `data/TRACEABILITY.md`, `assumptions.md`, `verification.md`, `hazop/design_changes_safety.md`, `drawings/utility-summary.md`, `hazop/worksheet.json` (meta), `build/make_drawings.py` |
| 4 | **Every HAZOP row carries a literal `basis` field** naming the azoth calc id and result, or the standard or procedure it rests on. 59 rows, 10 nodes, 38 high / 21 medium, 12 basis-invalidating actions — all unchanged. | `hazop/worksheet.json` |
| 5 | **V-302 stated as carried open with no orifice**, with the reason the API 520 gas form does not apply and the two routes that would close it. | `hazop/report.md` §14.2, `verification.md` ("V-302 carried open") |
| 6 | **The HAZOP basis recorded.** The 10-node review ran on the 100 MW basis; the eight nodes whose numbers move require re-examination at 111.30 MW, not a re-run. | `hazop/report.md` §14.1, `hazop/basis.md` ("Rev B basis change"), this file §5 |
| 7 | Drawings' title blocks and note panels updated to the Rev B basis; the stream table values on the sheets are labelled as the 100 MW HAZOP basis. | `build/make_drawings.py` |

No notebook was modified. Nothing was committed. No binary was rebuilt in this session: the planner runs
`build/make_report.py`, `build/make_workbook.py` and `build/make_drawings.py`.

## 2. The basis that is now frozen

| Quantity | Value | Source |
|---|---|---|
| Hydrogen | **2.000 t/h** at 70 barg, 40 °C, 99.97 mol% | `process.gibbs_reactor` at 386.58 mol/s + PSA 0.90 |
| Capture | **90.0 %** overall | 90 % on the produced total |
| CO₂ produced | **22.41 t/h** (12.03 syngas + 10.39 flue) | azoth syngas + carbon balance |
| CO₂ captured / emitted | **20.17 / 2.24 t/h** (10.09 / 1.12 t per t H₂) | 90 % split |
| Total natural gas | **111.30 MW LHV = 8.24 t/h** (5.63 process + 2.61 fuel) | root of demand = budget |
| Fired duty | **55.20 MW** (island, η 0.90, LP coil 19.85 MW) | `process.heater` + island balance |
| Energy margin | **0.00 MW at 3.0 GJ/t** | 106.8 MW at 2.5 GJ/t; 121.5 MW at 4.0 GJ/t |
| LHV efficiency | 59.9 % | 66.63 MW H₂ LHV / 111.30 MW gas |
| CAPEX | **384.80 MUSD** installed (class 4, 269–577) | `process.topsides_facility_cost` + HAZOP delta |
| OPEX | **40.13 MUSD/y** | gas 19.23, electricity 3.53, amine 0.73, T&S 2.42 + the rest |
| Levelised cost | **4 957 USD/t H₂ (4.96 USD/kg)**, 492 USD/t CO₂ | CRF 0.101853, 8 000 h/y |
| Schedule | **53 weeks**, 31 activities | `report/schedule.md` (unchanged) |

**How the root was found.** With the product fixed at 2.0 t/h the reformer feed is 386.58 mol/s and the
furnace duties are fixed except the LP reboiler coil, which rises with the CO₂ entering both absorbers.
Demand and budget are then both linear in the total gas rate: at 100/105/110/115 MW the margins are
−8.88/−4.95/−1.02/+2.91 MW, and the interpolation gives 111.30 MW, identical to the closed-form root.
Sensitivity: 108.2 MW if the 3.7 MW electric load is imported instead of charged 1:1; 111.9 MW on the pure
mean-cp island; 106.8–121.5 MW across the 2.5–4.0 GJ/t amine band.

## 3. The two numbers that must not be separated

- **111.30 MW and 2.0 t/h are one basis.** At 100 MW the plant makes 1.795 t/h; at 111.30 MW it makes 2.0.
  Both lie on the same 59.9 % line. Quoting "100 MW, 2.0 t/h" is quoting a point that does not exist.
- **90 % capture at 111.30 MW means 22.41 t/h of CO₂ produced and 20.17 t/h captured**, not the 18.12 t/h of
  the 100 MW basis. The captured tonnage rises with the gas rate; the capture *fraction* is what is held.

## 4. Open items

| ID | Open item | Effect if unresolved | Owner |
|---|---|---|---|
| O-1 | **The basis moved to 111.30 MW.** The client must accept a 111.30 MW gas rate for 2.0 t/h, or a 100 MW rate for 1.795 t/h. | the headline product or the nameplate is wrong | planner / client |
| O-2 | **Electric load charged 1:1 as gas.** Importing the 3.68 MW puts the root at 108.2 MW; on-site generation at 39 % puts it above 120 MW. | ±3 % on the gas rate, from a convention not a calculation | process |
| O-3 | **Convection section 2.98 MW short of the LP coil** above a 150 °C stack at the converged duty. The cost model already carries a 13.53 MW auxiliary boiler (20.49 t/h) that the energy balance does not. | the two accounts double-count or omit ~13.5 MW of fuel | process |
| O-4 | **CAPEX re-priced at 111.30 MW.** The six-tenths re-scale (A37) on the priced 100 MW equipment set gives 384.80 MUSD; the class-4 band is 269–577 MUSD. | closed by the Rev C re-price; the priced 100 MW set remains the base | field |
| O-5 | **V-302 two-phase relief carried open with no orifice.** Omega sizing or a knockout drum required. | the train's worst credible event has no credited device | safety |
| O-6 | **Flue pCO₂ not recomputed** at the +41 % fuel gas; the 3.0 GJ/t duty is the centre of the band and 4.0 GJ/t is realistic for a 9–11 kPa stream. | 10 % on the gas rate (121.5 MW at 4.0 GJ/t) | process |
| O-7 | **Island is mean-cp arithmetic** around two azoth exchanger duties. | 0.5 % on the root (111.9 MW) | process |
| O-8 | **OPEX partially re-based.** Gas, electricity, amine and T&S scale with the basis; the HAZOP delta (2.99 MUSD/y) and the boiler fuel line are held at their 100 MW values. | ±0.7 MUSD/y | field |
| O-9 | **HAZOP re-examination** of nodes 2, 3, 5, 6, 7, 8, 9 and 10 at 111.30 MW. | rows whose consequence numbers moved are un-reviewed at the new rate | safety / process |
| O-10 | **Drawing stream tables** carry the 100 MW values, labelled as such; the planner rebuilds them. | a drawing note, not a result | planner |
| O-11 | **The relief, CO₂ specification and store items of the HAZOP remain open** (HAZ-43 water spec, HAZ-47 injectivity, HAZ-56 dense-phase device, HAZ-57 E orifice fire case). | unchanged by Rev B; carried as HAZOP actions | safety / pvt |

## 5. The HAZOP and the revised rate

The independent 10-node HAZOP was run **on the 100 MW basis**: 7.408 t/h of gas, 52.98 MW fired, 1.973 t/h
modelled, 18.12 t/h captured. Its method, node list, 59 rows, ratings and 12 basis-invalidating actions
stand, and no row was edited for Rev B — the `basis` field added to each row records the source, not a new
finding.

What the revised rate changes is the size of the numbers behind eight of the ten nodes. Those nodes — 2
(reformer), 3 (fuel and flue), 5 (syngas amine), 6 (flue amine), 7 (PSA and H₂), 8 (CO₂ train), 9
(utilities) and 10 (relief and flare) — require **re-examination at 111.30 MW**: the same rows, the same
guidewords, the same team's questions, re-answered against 55.20 MW fired, 10.39 t/h of flue CO₂, 30.8 t/h
of reboiler steam and 22.41 t/h of CO₂ through the train. Nodes 1 and 4 do not move. This is not a re-run
of the HAZOP, and the worksheet must not be presented as having been reviewed at the new rate.

## 6. How to verify this close-out

```bash
# from case-studies/azoth-feed-09/, in the repository virtual environment
../../.venv/bin/python model/basis_solve.py        # prints the four-rate table, the root and the band
../../.venv/bin/python build/make_report.py        # rebuilds HTML/DOCX/PDF from report/AZ-FEED-09-Report.md
../../.venv/bin/python build/make_workbook.py      # rebuilds the workbook from model/*.json
../../.venv/bin/python build/make_drawings.py      # rebuilds BFD/PFD with the Rev B title block
```

Checks that must pass: every headline number in `README.md` and `report/AZ-FEED-09-Report.md` matches
`model/basis_solve.json`; no document contains 339.3 MUSD, 48 weeks, a 27.1 MW reformer, a 37.0 MW fired
duty or the phrase "closes with heat integration" except where a document is explicitly comparing Rev A
with Rev B (`hazop/design_changes_*.md`, `model/field_results.json` `baseline_rev_a`, and the schedule's
reproduction of the 20-activity baseline); and every row of `hazop/worksheet.json` carries a non-empty
`basis` field.
