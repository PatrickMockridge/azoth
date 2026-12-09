# AZ-FEED-09 — blue hydrogen FEED case study

Rev B · 9 December 2026 · SMR + CCS, St Fergus / Peterhead · **screening/FEED, not for construction**
· 2.0 t/h H₂ at 90 % capture on 111.30 MW total natural gas · issued after an independent 10-node HAZOP.

Rev B replaces the frozen 100 MW basis with the solved one. The 100 MW premise does not hold 2.0 t/h at
90 % capture; the basis solve in [`model/basis_solve.json`](model/basis_solve.json) finds the gas rate
that does, and §"The basis" below states the price.

## Headline

| | Value |
|---|---|
| Hydrogen | **2.000 t/h at 70 barg, 40 °C, 99.97 mol%** (ISO 14687 Grade D); 275.58 mol/s at the PSA, 306.20 mol/s to it |
| Capture | **90.0 % overall** |
| CO₂ produced | **22.41 t/h** — 12.03 t/h from the shifted syngas, 10.39 t/h from the flue |
| CO₂ captured / emitted | **20.17 / 2.24 t/h**; 10.09 t captured and 1.12 t emitted per t H₂ |
| Total natural gas | **111.30 MW LHV = 8.24 t/h** — 5.63 t/h reformer feed, 2.61 t/h fuel |
| Fired duty | **55.20 MW** (reformer island, η 0.90, LP reboiler coil 19.85 MW inside it) |
| Energy margin | **0.00 MW at 3.0 GJ/t** — the root of demand = budget (58.87 MW); 106.8 MW at 2.5 GJ/t, 121.5 MW at 4.0 GJ/t |
| LHV efficiency | 59.9 % (66.63 MW of H₂ LHV out of 111.30 MW of gas in) |
| CAPEX | **384.80 MUSD installed** (AACE class 4, −30/+50 %: 269–577), re-priced at 111.30 MW from the 100 MW equipment set (six-tenths, A37) |
| OPEX | **40.13 MUSD/y** |
| Levelised cost | **4 957 USD/t H₂ (4.96 USD/kg)**, 492 USD/t CO₂ captured, CRF 0.101853 |
| Schedule | 53 weeks, 31 activities |
| Relief case | blocked outlet on the syngas absorber, 6.681 kg/s two-phase — **carried open with no orifice** |

## How this was produced

One DeepSeek Harness session (the `azoth` DSH app) ran the FEED, the independent HAZOP and a
close-out round: 11 assistant messages, 127 tool calls and 15 agent sessions over about 55
minutes. The prompts are verbatim in [`PROMPTS.md`](PROMPTS.md); the transcript is not
committed. The close-out solved the basis and rewrote this package to Rev B.

## Lessons carried into the harness

The two rounds and the close-out changed the harness, not only this package:

- the planner scores five scope factors and `azoth-planner-assistant` signs off before
  delegation and before the report, with low/medium/high bands and a fail-safe high for an
  unscored plan;
- a headline assumption cannot use a manual falsifier at high risk, and a consistency basis
  must pass before high-risk delegation;
- the delegation and report gates hold `team_task_create`, a lead `subagent`, `close` and a
  final `report/` write until the sign-off;
- `azoth-run-calculation`, `azoth-provenance-verification` and
  `azoth-final-report-writing-style` now carry the convergence, run-not-transcribe and
  revision-diff rules, and the lead, specialist and reviewer roles require them.

## The basis

The frozen basis said 100 MW of gas, 75 MW to the reformer and 25 MW to fuel, and 2.0 t/h of hydrogen.
The rev-B reformer island does not support that pair: at 2.0 t/h the furnace alone fires 55.20 MW
against a gross fuel budget of 48.29 MW at 100 MW, and the amine duty on the CO₂ entering both
absorbers adds to it as the gas rate rises.

The solve holds the product at 2.0 t/h and the capture at 90 %, and lets the gas rate move. Demand
(fired duty + 0.88 MW H₂ compression + 1.79 MW CO₂ compression + 1.0 MW BOP) equals budget (external
fuel + tail-gas LHV) at **111.30 MW**. Three gas rates were run through `process.gibbs_reactor`
(381.32, 386.58 and 400 mol/s) and the product is linear in the feed to 0.01 %, so the 2.0 t/h feed is
386.58 mol/s; the four total-gas rates 100/105/110/115 MW give margins −8.88/−4.95/−1.02/+2.91 MW and
the interpolation lands on the closed-form root.

Two consequences must travel with the number:

- **The plant is a 111.30 MW gas plant, not a 100 MW one.** Held at 100 MW the same model closes at
  **1.795 t/h** of hydrogen, not 2.0. The two points lie on one line of 59.9 % LHV efficiency: this
  island converts gas to hydrogen at 59.9 %, and the product follows from the gas rate.
- **The root is a convention as much as a calculation.** The 3.68 MW of electric load is charged as
  1 MW of gas per MW of power, as the rev-A closure did. Importing that power puts the root at
  108.2 MW; generating it on site at 39 % puts it above 120 MW. The 3.0 GJ/t amine duty is the
  centre of the vendor band (106.8–121.5 MW over 2.5–4.0 GJ/t).

## Three findings that most affect feasibility

1. **The energy basis is a line, not a point.** The reformer island, the amine reboiler coil and the
   CO₂ compression all scale with throughput, so the closure is 59.9 % LHV efficiency. Any product can
   be held if the gas rate moves with it. The 100 MW nameplate and the 2.0 t/h product cannot both hold,
   and the frozen basis's 66 % efficiency was an allocation, not a closure.
2. **The flue-gas amine is the largest single steam and equipment item.** The methane slip carries
   3.28 t/h of carbon to the burners, so the flue amine sees 10.39 t/h of CO₂, not the 5.03 t/h a 75/25
   carbon split would imply, and it must remove 78.4 % of it for the overall 90 % (20.17 t/h captured,
   2.24 t/h emitted). At 3.0 GJ/t that is 8.66 MW of reboiler duty on a stream at 9.41 kPa pCO₂.
3. **The governing relief case has no device.** Blocked outlet on T-101 is 6.681 kg/s two-phase at
   37.41 bara. The API 520 gas equation does not apply — the port returns a two-phase isentropic
   exponent of 260 574 and no mixture-property method exists in azoth — so V-302 is carried open with
   no orifice. That is a stated position, not an omission: see §6 of the report.

## What this is built from

Notebook 09 (PR #149) is the frozen concept basis and is **not modified**. The FEED adds a Gibbs heat
and material balance, the basis solve, equipment sizing, H₂ and CO₂ compression, CO₂ conditioning,
relief and consequence screening, a CO₂ export/storage screen, cost and schedule, a workbook and
drawings. Every process number is an `azoth_calc` result or arithmetic on one; the JSON carries the
calc id, the verification rung and the warnings beside each value.

## Deliverables

| Document | File |
|---|---|
| Engineering report (PDF/DOCX) | [`report/AZ-FEED-09-Report.pdf`](report/AZ-FEED-09-Report.pdf), [`.docx`](report/AZ-FEED-09-Report.docx) |
| Basis solve (the Rev B decision) | [`model/basis_solve.json`](model/basis_solve.json), [script](model/basis_solve.py) |
| HAZOP basis and report | [`hazop/basis.md`](hazop/basis.md), [`hazop/report.md`](hazop/report.md) |
| HAZOP worksheet, 59 rows | [`hazop/worksheet.json`](hazop/worksheet.json) |
| Safety case draft | [`hazop/safety_case.md`](hazop/safety_case.md) |
| Calculation workbook | [`data/AZ-FEED-09-Workbook.xlsx`](data/AZ-FEED-09-Workbook.xlsx) |
| BFD / PFD | [`drawings/AZ-FEED-09-BFD-001.pdf`](drawings/AZ-FEED-09-BFD-001.pdf), [`-PFD-001.pdf`](drawings/AZ-FEED-09-PFD-001.pdf) |
| Model scripts and JSON | [`model/`](model/) |
| Assumption register | [`assumptions.md`](assumptions.md) |
| Verification log | [`verification.md`](verification.md) |
| Schedule | [`report/schedule.md`](report/schedule.md) |
| Close-out record | [`CLOSEOUT.md`](CLOSEOUT.md) |
| The prompts, verbatim | [`PROMPTS.md`](PROMPTS.md) |

## Engineering content

| Area | What the package contains | Where |
|---|---|---|
| Reforming | Gibbs equilibrium at 850 °C / 25 bara / S/C 3.0, 540.08 mol/s at 2.0 t/h; HTS 350 °C and LTS 200 °C over the four WGS species with methane inert | `hmb_results.json` |
| Reformer island | E-103 4.02 MW, E-101 5.70 MW, convection coils, LP reboiler coil 19.85 MW, fired 55.20 MW at η 0.90 | `basis_solve.json`, `hmb_results.json` |
| Capture | syngas amine 12.03 t/h, flue amine 10.39 t/h at 9.41 kPa, 78.4 % flue removal, 18.68 MW reboiler | `hmb_results.json` |
| Compression | H₂ 31→71 bara 0.88 MW; CO₂ 1.9→111 bara 1.79 MW in four stages | `core_h2_results.json`, `equipment_results.json` |
| CO₂ conditioning | 806 kg/m³ dense phase at 110 barg / 20 °C, 25.0 m³/h, mol sieve to <50 ppmv H₂O | `pvt_results.json` |
| Equipment | reformer 144 tubes, WHB, shift beds, absorber diameters, PSA 10 beds, CO₂ train | `equipment_results.json` |
| Relief and consequence | PSV register V-301/302/304/305, header 7.237 kg/s, H₂ dispersion and jet fire (screening) | `relief_results.json`, `consequence_results.json` |
| Cost and schedule | class-4 CAPEX 384.80 MUSD, OPEX 40.13 MUSD/y, 53-week plan | `field_results.json`, `report/schedule.md` |

## Reproduce

```bash
# from this directory, in the repository virtual environment
../../.venv/bin/python model/process_hmb.py
../../.venv/bin/python model/basis_solve.py            # add --json to rewrite the computed block
../../.venv/bin/python model/process_equipment.py
../../.venv/bin/python model/core_h2.py --write
../../.venv/bin/python model/safety_relief.py
../../.venv/bin/python model/safety_consequence.py
../../.venv/bin/python model/pvt_co2_export.py
../../.venv/bin/python model/field_cost.py
../../.venv/bin/python build/make_workbook.py
../../.venv/bin/python build/make_drawings.py
../../.venv/bin/python build/make_report.py           # markdown -> HTML -> DOCX/PDF via /usr/bin/soffice
```

## Limitations

Screening throughout: `partially_verified` azoth ids, no PSA, amine-rate, kinetics, combustion or
reformer-furnace model, no embrittlement, permeation or explosion model, generic dispersion and jet
fire that do not represent buoyant invisible H₂ flames, and a CO₂ reference model with no root at
30 °C / 111 bar.

The basis solve carries four limitations of its own: the island balance is mean-cp arithmetic around
azoth exchanger duties; the electric load is charged 1:1 as gas; the flue amine is quoted at the centre
of the 2.5–4.0 GJ/t band on a dilute stream; and the convection section cannot carry the whole LP coil
above a 150 °C stack (2.98 MW short), so the auxiliary boiler the cost model prices is not in the
energy balance.

CAPEX is re-priced at 111.30 MW from the 100 MW equipment set (six-tenths, A37); the fuel side of the 111.30 MW basis is 11.3 % larger and
a six-tenths re-scale gives about 385 MUSD, inside the class-4 band. The reformer is priced as a
reactor, not a fired furnace, so the CAPEX is a floor. The CO₂ store depth, injectivity, pipeline
length and cost prices are assumptions (see [`assumptions.md`](assumptions.md)). The HAZOP ran on the
100 MW basis and the affected nodes need re-examination at 111.30 MW — see
[`hazop/report.md`](hazop/report.md) §14 and [`CLOSEOUT.md`](CLOSEOUT.md).
