# HAZOP basis — AZ-FEED-09 blue hydrogen FEED (frozen for independent review)

Rev B · 9 December 2026 · 2.0 t/h H2 at 90 % capture on 111.30 MW total NG · onshore north-east Scotland · screening/FEED, not for construction

**Basis status.** Rev B solves the basis at **111.30 MW total natural gas (8.24 t/h)** for 2.0 t/h H₂ at
90 % capture; the solve is in [`model/basis_solve.json`](../model/basis_solve.json) and its result is in
[`hazop/report.md`](report.md) §14. This document was the HAZOP basis, and its tables, stream table and
equipment duties below are the **100 MW basis the independent HAZOP actually ran on**. They are kept as
the HAZOP record; the Rev B values that move are listed in "Rev B basis change" at the end, and the
nodes needing re-examination are named in `hazop/report.md` §14.

## Design intent

A 100 MW (natural gas LHV) blue hydrogen plant at St Fergus/Peterhead: fired steam methane
reforming at 850 °C, 25 bara and steam-to-carbon 3.0; HTS/LTS shift; amine CO₂ capture on the
shifted syngas and on the reformer flue gas; PSA purification to 99.97 mol% H₂ (ISO 14687:2019
Grade D); 2.0 t/h hydrogen at 70 barg, 40 °C at the battery limit; and 18.1 t/h of CO₂ captured at
90 % overall, exported as dense phase at 110 barg, 20 °C to a Scottish North Sea store. The product
is 65.8 MW LHV, so the overall LHV efficiency is about 66 %. The SMR is the base case; an ATR + ASU
alternative is screened and does not displace it (see the report).

**The plant is a net exporter of nothing and a net emitter of 2.0 t/h CO₂.** Ninety per cent of the
carbon that crosses the battery limit is captured; the remaining 10 % leaves the stack.

## Battery limits

- **In:** natural gas at the site gate (7.407 t/h, 94.0 CH₄ / 4.0 C₂H₆ / 0.8 C₃H₈ / 0.2 n-C₄H₁₀ /
  0.6 CO₂ / 0.4 N₂ mol%, 48.6 MJ/kg LHV), assumed 40 barg and ambient; electric power import at
  11 kV (≈3.4 MW); cooling water 5–15 °C; BFW make-up.
- **Out:** hydrogen 2.0 t/h at 70 barg / 40 °C; CO₂ 18.1 t/h at 110 barg / 20 °C, <50 ppmv H₂O,
  <0.5 % non-condensables, to the export pipeline; flue gas to stack (2.0 t/h CO₂); condensate to
  drain; LP steam export is not in the basis.

## Key equipment

Tags in this table are the process tags. The safety-case relief table (hazop/safety_case.md) uses
relief tags **V-301** (LTS separator at 473 K — *not* the 40 °C condensate drum V-102), **V-302**
(T-101 absorber / PSA feed), **V-304** (V-103 PSA product buffer) and **V-305** (CO₂ compressor
suction drum, 1.7–1.9 bara — *not* the 50 barg mol sieve V-201). The dense-phase export line X-301
at 122/134 bara is a separate device and is not sized in this package.

| Tag | Service | Duty (MW) | Size | Design P/T | Material |
|---|---|---|---|---|---|
| V-101 | NG knock-out drum | – | D 0.9 × 2.6 m T/T | 40 barg / 100 °C | SA-516-70N + 3 mm CA, 316L mesh |
| A-101 | ZnO desulphurisation guard | – | 1.5 m³ catalyst | 40 barg / 400 °C | 316L / CS + CA |
| R-101 | Fired SMR, 144 tubes | 29.6 process; 53.0 fired incl. the LP coil (33.2 excl., rev B) | 144 tubes, 850 °C outlet | 30 barg / 900 °C | HK40/HP40-Mod tubes, CS shell |
| E-101 | Waste-heat boiler + steam drum | 5.5 | 8.4 t/h at 25 bara (rev B; was 12.2 MW / 18.5 t/h) | 30 barg / 300 °C | CS + CA |
| E-103 | Reformer feed/effluent exchanger (rev B) | 3.7 | effluent 850 → 650 °C, feed 227 → 498 °C | 30 barg / 600 °C | 316L tubes / CS + CA |
| E-104 | HTS/LTS intercooler, BFW preheat (rev B) | 2.5 | HTS 350 → 200 °C | 30 barg / 400 °C | CS + CA / 316L |
| E-106 | Convection-section feed preheat coil (rev B) | 0.7 | feed 498 → 550 °C | 30 barg / 600 °C | CS + CA |
| E-107 | Convection-section LP reboiler-steam coil (rev B) | 17.8 | 28.2 t/h at 2.5 bara from BFW 105 °C | 6 barg / 200 °C | CS + CA |
| E-108 | Convection-section reaction-steam coil (rev B) | 6.7 | 10.2 t/h at 25 bara | 30 barg / 350 °C | CS + CA |
| R-102 | HTS shift (Fe-Cr) | adiabatic | 0.99 m³, GHSV 4000 h⁻¹ | 30 barg / 450 °C | CS + CA / Fe-Cr |
| R-103 | LTS shift (Cu-Zn) | adiabatic | 1.51 m³, GHSV 2000 h⁻¹ | 30 barg / 300 °C | CS + CA / Cu-Zn |
| E-102 | Process-gas cooler | 8.8 | – | 35 barg / 250 °C | 316L |
| V-102 | Condensate drum (relief tag V-301) | – | D 1.2 × 3.6 m T/T, 8.7 t/h condensate | 35 barg / 100 °C | 316L |
| T-101 | Syngas amine absorber (relief tag V-302) | – | D 1.0 m, 12 m packing, 15 m T/T | 33 barg / 80 °C | 316L |
| T-102 | Syngas stripper + reboiler | 9.9 | D 1.2 × 18 m | 5 barg / 150 °C | 316L |
| T-103 | Flue-gas amine absorber | – | D 3.2 m, 14 m packing, 18 m T/T | 0.5 barg / 90 °C | 316L |
| T-104 | Flue stripper + reboiler | 6.9 | D 1.0 × 16 m | 5 barg / 150 °C | 316L |
| V-103 | PSA, 10 beds (relief tag V-304) | – | Vendor, 31 bara, 2 min cycle, 90 % recovery | 35 barg / 60 °C | CS + CA / 316L |
| K-101 | H₂ compressor, 2 stages | 0.85 | 31 → 46.915 → 71 bara, intercooled 40 °C | 80 barg / 150 °C | 316L, ASME B31.12 |
| K-201…K-204 | CO₂ compressor, 4 stages | 0.44 / 0.42 / 0.40 / 0.35 | 1.9 → 5.25 → 14.5 → 40.1 → 111 bara | 8 / 20 / 50 / 130 barg | CS + CA dry, 316L wet |
| E-201…E-204 | Intercoolers / product cooler | ≈ stage power | 40 / 40 / 40 / 20 °C | as stage | 316L wet, −29 °C limit |
| V-201 | CO₂ mol-sieve dehydration (relief tag V-305) | – | 1.7 m³ (2 × 0.8), 1839 → <50 ppmv H₂O | 50 barg / 120 °C | CS + CA, 316L |
| P-101 A/B | Amine circulation | 0.17 | 250 m³/h at 90 m, 2 × 100 % | 10 barg / 80 °C | 316L |
| P-102 A/B | Flue-gas amine circulation (rev B) | 0.12 | 172 m³/h at 60 m, 2 × 100 % | 6 barg / 80 °C | 316L |
| K-100 | NG inlet compressor — conditional, NOT installed | – | only if the gate pressure is below 25 bara | 45 barg / 100 °C | CS + CA |
| E-105 | Trim air cooler | 0.5 | ambient −15…30 °C | 10 barg | CS + CA |

## Material and heat balance that the nodes sit on

| Stream | kg/h | kmol/h | P (bara) | T (°C) | Note |
|---|---|---|---|---|---|
| NG to battery limit | 7 407 | 432.5 | 40 | 15 | 75 MW process + 25 MW fuel |
| Reformer feed (CH₄-equiv + steam) | 24 050 | 1 373 | 25 | 550 | S/C 3.0; 550 °C is the rev B tube inlet (was 400 °C) |
| Reformer outlet | – | 1 918 | 25 | 850 | 532.7 mol/s, 48.0 mol% H₂ |
| LTS outlet to knockout | – | 1 847 | 25 | 200 | CO 0.82, CO₂ 74.9, H₂ 302 mol/s (513.11 mol/s) |
| Condensate | 8 722 | – | 31 | 40 | knocked out before the amine |
| Syngas to amine | – | 1 434 | 31 | 40 | CO₂ 11.86 t/h (398.28 mol/s) |
| PSA feed (dry, CO₂-free) | – | 1 164 | 31 | 40 | H₂ 302 mol/s + CH₄ 19.6 (323.4 mol/s) |
| H₂ product | 1 973 (2.0 basis) | 978 | 71 | 40 | 99.97 mol%, −1.37 % vs 2.0 t/h |
| PSA tail gas to burners | 1 496 | 185.6 | 1.2 | 40 | LHV 23.29 MW, carbon 3.24 t/h |
| Flue gas to flue amine | – | 2 068 | 1.01 | 120 | 8.27 t/h CO₂, pCO₂ 9.2 kPa dry |
| CO₂ product | 18 124 | 411.6 | 111 | 20 | 806 kg/m³ dense phase, 22.5 m³/h |

**Energy closure (rev B, after the process HAZOP close-out).** The 25 MW "net fuel/utility after
tail-gas credit" is a *net* figure: gross fired + utility demand is 25.0 + 23.29 = **48.29 MW**.
The rev A reading left 27.1 MW for a 36.97 MW cold-feed fired duty and called the plant "about
9 MW short" on an *assumed* feed/effluent and convection integration. The integration is now
designed and modelled (`model/process_hmb.py reformer_island`): E-103 3.67 MW, convection feed
coil E-106 0.71 MW, reaction-steam coil E-108 6.67 MW, LP reboiler coil E-107 17.83 MW, at a
fired efficiency of 0.90 (A-28, replacing A-08's 0.80). The effluent releases **9.16 MW between
850 °C and the 350 °C HTS inlet**, so E-101 raises 8.4 t/h, not 18.5 t/h, and 10.2 t/h of the
reaction steam is fired. The fired duty is **52.98 MW** and the demand **56.46 MW** against
48.29 MW: **margin −8.18 MW** (range −4.58 to −14.31 MW over 2.5–4.0 GJ/t). The integration is
worth 3.8 MW on the reformer, not 8.9 MW, and the reboiler steam pays for it. **The 90 % capture /
2.0 t/h combination is not achievable at 100 MW.** Rev B solves the closure with the amine duty at
3.0 GJ/t on the CO₂ entering both absorbers and finds it at **111.30 MW total NG**: demand = budget =
58.87 MW, fired 55.20 MW, margin 0.00. Held at 100 MW the same model gives **1.795 t/h**. Both points
sit on one line of 59.9 % LHV efficiency, so the 100 MW nameplate and the 2.0 t/h product cannot both
hold. A full row-by-row disposition is in `hazop/design_changes_process.md`.

## Relief and safety case

Governing case: **blocked outlet on the syngas absorber / PSA feed (T-101, relief tag V-302),
6.68 kg/s (24.05 t/h) two-phase at 37.4 bara / 313 K** — 8.6× the largest fire case. The port
returns a two-phase isentropic exponent (260 574) where a gas kappa is expected, so the API 520 gas
equation must **not** be applied: use the omega method or fit a knockout drum ahead of the PSV.
That tag therefore has a load and no final orifice in this package, deliberately.

| Relief tag | Vessel | Governing case | Load | PSV | Set / relieving (bara) |
|---|---|---|---|---|---|
| V-301 | LTS separator (473 K) | blocked outlet | 6.68 kg/s vapour, k 1.346, M 0.0125 | M orifice (3.60 in² req.) | 27.5 / 30.2 |
| V-302 | T-101 absorber / PSA feed | blocked outlet | 6.68 kg/s **two-phase** | no orifice — omega/knockout required | 34.1 / 37.4 |
| V-304 | PSA product buffer (V-103) | blocked outlet | 0.556 kg/s (2.0 t/h) vapour | E orifice (0.170 → 0.196 in²) | 78.1 / — |
| V-305 | CO₂ compressor suction drum (1.7–1.9 bara) | fire (9.42 m², assumption) | 0.776 kg/s (2 795 kg/h) | K orifice (1.690 → 1.838 in²) | 2.5 / — |
| Header | LP flare | sum of simultaneous | 7.237 kg/s (26 052 kg/h) | – | – |

CO₂ dense-phase relief: at the relieving pressure (134.2 bara) the fluid is 840 kg/m³ and Z 0.307;
below the triple point (5.18 bar, 216.6 K) letdown forms dry ice. Relief hardware is a rupture disc
plus restriction or a vendor-qualified dense-phase PSV; it must not be sized as an ideal gas.

Hydrogen consequence (screening only): 6.35 mm hole at 71 bara gives 0.117 kg/s; the Gaussian model
puts the LFL contour at 31.9 m and the point-source jet fire at 5.40 m to 4.73 kW/m². **These are
screening.** The Gaussian model has no buoyant-rise term, an H₂ flame is nearly invisible and its
radiation is not the design parameter; the design envelope is the detonable 18–59 vol% cloud, and
layout needs CFD plus UV/IR detection. No azoth model covers detonation, embrittlement or permeation.

PSA fast cycling: 2 min cycle = 262 800 cycles/y per bed (5.26 × 10⁶ over 20 years), not the
9 000/y of an earlier draft; ASME B31.12 and VIII-2 fatigue assessment required (A29).

Amine degradation: O₂ (3 vol% dry in the flue), NOx and SO₂ drive heat-stable salts; reclaimer and
corrosion allowance 2–4 mm/y; the flue gas is dilute (pCO₂ 9.2 kPa), so the flue unit should be
read at the **upper** end of 2.5–4.0 GJ/t. No rate model exists; vendor guarantee required.

H₂ embrittlement/permeation: ASME B31.12 material and hardness rules for the 70 barg export and the
PSA cycling; no H₂S in the syngas, so ISO 15156 (NACE) is not triggered. Assessment, not calculation.

## Operating envelope

Turn-down to 60 % of design; reformer 750–850 °C outlet; 25–30 bara; PSA 28–31 bara; H₂ export
65–71 bara; CO₂ export 100–111 bara and 5–30 °C; ambient −15 to +30 °C; cooling water 5–15 °C;
50 Hz; 8 000 h/y. Start-up: NG and steam to the reformer, PSA on manual, CO₂ train on recycle;
shutdown: reformer trip → PSA vent → CO₂ depressurisation to the vent, never to the flare.

## HAZOP nodes (exactly these 10)

1. **NG reception, metering, compression and desulfurization** — V-101, K-100 (inlet compressor if
   the gate pressure is below 25 bara), A-101, metering.
2. **SMR feed preheat, steam mixing and reformer tubes** — E-103 feed/effluent, M-100 steam mixer,
   R-101 tubes, fuel/air ratio, E-101 waste-heat boiler.
3. **SMR fuel gas, burners, flue-gas duct and stack** — fuel gas train, burners, radiant/convection
   sections, ID fan, stack, flue-gas tie-in to T-103.
4. **HTS/LTS WGS and process-gas cooling/condensate** — R-102, R-103, E-102, V-102, condensate
   drain.
5. **Amine CO₂ capture — shifted syngas** — T-101 absorber, T-102 stripper/reboiler, solvent
   circulation P-101, lean/rich exchangers, reclaimer.
6. **Amine CO₂ capture — reformer flue gas** — T-103 absorber, T-104 stripper/reboiler, flue-gas
   cooler, blower, wash section.
7. **PSA purification, tail-gas recycle and H₂ product compression to 70 barg** — V-103 PSA,
   tail-gas line to the burners, K-101, product buffer, 70 barg export.
8. **CO₂ compression, dehydration and 110 barg dense-phase export** — K-201…K-204, E-201…E-204,
   V-201 mol sieve, P-201, export metering and pipeline.
9. **Steam/BFW, cooling water and utility interconnections** — E-101 steam drum, BFW pumps,
   deaerator, cooling-water circuit, instrument air, power import, LP steam to the reboilers.
10. **Relief, flare, blowdown and emergency depressurization** — PSV-301…305, LP flare header,
    blowdown valves, ESD, H₂ and CO₂ detection.

## Guidewords

NO / NOT, MORE (flow, pressure, temperature, level, composition), LESS, REVERSE, AS WELL AS
(contaminants, water, other phase, utility), PART OF, OTHER THAN (startup, shutdown, maintenance,
utility failure, instrument failure). Use only where meaningful.

## Requested worksheet output

One row per deviation: node, guideword, deviation, cause, consequence, existing safeguard, severity
S1–S4, likelihood L1–L4, risk (low/medium/high), action, action owner, status — `hazop/worksheet.json`,
and `hazop/report.md` with method, team, nodes, top findings, actions that invalidate the basis and a
close-out table. Flag any finding that invalidates 90 % capture, 2.0 t/h H₂, 70 barg H₂, 110 barg CO₂
or the relief case. Do not invent library results; numbers come from `report/`, `data/` and
`model/*_results.json` with their calc_ids, and anything missing is an action to calculate it.

## Rev B basis change

The HAZOP ran on the 100 MW basis. Rev B replaces it with the solved rate; the values that move are
below, and `model/basis_solve.json` carries the calc ids.

| Quantity | 100 MW basis (what the HAZOP used) | Rev B (111.30 MW) |
|---|---|---|
| Total natural gas | 7.408 t/h / 100 MW | **8.24 t/h / 111.30 MW** |
| Process / fuel split | 75 / 25 MW | 76.03 / 35.27 MW |
| Fired duty | 52.98 MW | **55.20 MW** |
| Demand versus budget | 56.46 vs 48.29 MW (margin −8.18) | **58.87 = 58.87 MW (margin 0.00)** |
| H₂ product | 2.0 t/h basis, 1.973 modelled | **2.000 t/h** |
| CO₂ produced / captured / emitted | 20.14 / 18.12 / 2.01 t/h | **22.42 / 20.18 / 2.24 t/h** |
| Syngas / flue amine CO₂ | 11.86 / 8.27 t/h | 12.03 / 10.39 t/h |
| Amine reboiler | 16.78 MW | 18.68 MW (coil 19.85 MW) |
| Compression (H₂ + CO₂) | 0.87 + 1.61 MW | 0.88 + 1.79 MW |
| LHV efficiency | 65.8 % (implied) | 59.9 % |
| CAPEX / OPEX / levelised | 360.86 MUSD / 37.16 / 4 619 USD/t | 360.86 priced (≈385 re-scaled) / 39.6 / 4 773 USD/t |

Nodes whose consequences move with the rate — 2, 3, 5, 6, 7, 8, 9 and 10 — require re-examination at
111.30 MW. That is a re-examination of the affected rows, not a re-run of the HAZOP: the method, the
node list and the worksheet stand.
