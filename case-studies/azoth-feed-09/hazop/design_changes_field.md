# AZ-FEED-09 — HAZOP design changes: cost, basis and schedule effect

Rev B · 9 December 2026 · Q6 field/economics answer to the independent HAZOP
([`hazop/report.md`](report.md), [`hazop/worksheet.json`](worksheet.json))

**Headline.** The HAZOP's design changes cost **+21.56 MUSD installed CAPEX**, taking the plant
from **339.30 MUSD to 360.86 MUSD** (+6.4 %), and **+2.99 MUSD/y of OPEX**, almost all of it the
fuel for the LP reboiler steam that has no source in the frozen basis. The plan moves from
**48 to 53 weeks**. The levelised cost — capital charge plus OPEX, not OPEX alone — goes from
**4 295 to 4 619 USD/t H₂** (+324 USD/t, +7.6 %) and from **474 to 510 USD/t CO₂ captured**.
The boiler that closes HAZ-53 takes the overall capture from 90.0 % to **79.3 %** unless its flue
is routed into the amine train.

Every cost is AACE Class 4, 2025 USD, CEPCI 810, location factor 1.15; the delta carries
−30/+50 % (15.1–32.3 MUSD). None of it is a quotation. Every number is reproduced by
`model/field_cost.py`, which writes [`model/field_results.json`](../model/field_results.json);
the azoth ids and the assumptions are named per row.

## 1. The table the brief asks for

| # | HAZOP-driven item | Rows | Cost delta (MUSD installed) | Basis (class 4) | Schedule effect |
|---|---|---|---|---|---|
| **D1** | **E-103 feed/effluent exchanger (6.0 MW) + convection feed-preheat coil (2.943 MW)** — the 8.943 MW the energy closure is short | HAZ-13, HAZ-12, HAZ-17 | **6.66** | two shell-and-tube exchangers (275 m² and 250 m²; U 50/25 W/m²K, LMTD 503/478 K) at 1.22 MUSD module × 3.4119 installed/module + **2.50 MUSD** reformer convection-bank addition (ductwork, supports, stack, burner trim) | **drives the plan**: the convection bank rides the reformer PO (A22, delivery 34) and is on the zero-float path; E-103 has 2 weeks of float (A21, delivery 38) |
| **D2** | **LP steam coil (4.60 MW, 7.74 t/h) + fired auxiliary boiler (20.49 t/h)** for the 28.23 t/h the basis has no source for | HAZ-53 | **6.72** | 700 m² convection coil (1.10 MUSD module × 3.4119) + **2.97 MUSD** packaged 21 t/h gas-fired boiler at 145 kUSD/t/h | boiler 14 weeks float (A23, delivery 30); the coil is in the A22 convection bank and inherits its criticality |
| **D3** | **V-306 knockout drum + re-sized LP flare** | HAZ-54, HAZ-55 | **5.14** | V-306 0.9 m × 3.5 m T/T, 40 barg, 5 t at 55.1 USD/kg (0.28 MUSD module × 3.4119) + **4.20 MUSD** flare package (tip, 60 m stack, ignition, KO drum, radiation study) at 161 USD per kg/h of the 26 052 kg/h | drum 8 weeks float (A24, delivery 26); flare 11 weeks (A25 34 → A31 erection to 42) |
| **D4** | **CO₂ dehydration to <30 ppmv** (V-201 1.2 m × 8 m → 1.35 m × 9.5 m) + water analyser trip | HAZ-43 | **0.91** | sieve 0.839 → 1.17 m³/bed (40 % mass-transfer-zone margin at 13.64 kg/h water, 8 h cycle), volume^0.6 on the package's own 0.826 MUSD column + 0.15 MUSD analyser | 18 weeks float (A26, delivery 32) |
| **D5** | **H₂ detection and UV/IR package** | HAZ-58 | **0.69** | 32 point H₂ detectors at 2 800 USD, 14 UV/IR at 6 500 USD, F&G panel 250 kUSD, engineering 150 kUSD, installation 60 % | 20 weeks float (A28, delivery 24), installed inside A13 |
| **D6** | **CO₂ dense-phase relief device** (X-301) | HAZ-56 | **0.85** | vendor-qualified rupture disc + restriction orifice + cold vent + qualification; kappa 14.30 and Z 0.254 bar the API 520 gas equation | 20 weeks float (A27, delivery 30), tied to compressor run-in |
| **D7** | **PSA fatigue assessment** (VIII-2 Pt 5 / B31.12, 262 800 cycles/y) | HAZ-40 | **0.25** | third-party cyclic assessment, 8 weeks, 2 engineers | **fabrication-release hold at wk 16**, not a network link; a bed change slips the PSA package 4 weeks and removes A11's float |
| **D8** | **CFD dispersion study** (buoyancy-aware) + detector siting | HAZ-58 | **0.35** | 10 weeks; the 31.9 m LFL and 5.40 m 4.73 kW/m² are SCREENING and are not layout distances | 8 weeks float, finish-to-finish gate on layout release (A30 → A06) |
| | **Total delta** | | **21.56** | 2.81 MUSD of module cost at 3.4119 + 11.21 MUSD of allowances | **+5 weeks, 48 → 53** |

The module-to-installed factor is the package's own 339.301/99.445. Allowances are carried at
installed cost and do not attract the estimator's bulks and project stack — a small understatement,
stated in A28.

## 2. The new total installed CAPEX

| Line | MUSD |
|---|---|
| rev-A total installed (unchanged, `model/field_results.json` `capex`) | 339.30 |
| HAZOP design-change delta (D1–D8, table above) | +21.56 |
| **Rev-B total installed CAPEX** | **360.86** |
| Class-4 band (−30/+50 % on the whole) | 252.6 – 541.3 |
| Class-4 band on the delta alone | 15.1 – 32.3 |

Two statements travel with that number. **It is a floor**, because the reformer is still priced as
a reactor and not as a fired furnace (rev-A risk R10, 1.20 MUSD purchased against a furnace that
would be several times that). And **it is not the whole HAZOP**: only 10 of the 59 rows are costed
here — the K-100 inlet compressor (HAZ-03, conditional on a gate pressure below 25 bara), the
V-101/A-101 relief, the burner-management and cause-and-effect packages, the gas analysers, the
ESD valve packages and the store work at HAZ-47 are either requirement changes or outside the
field/economics group.

## 3. Levelised cost, before and after

Convention: annual capital charge = CRF (8 %, 20 years) = **0.101853** on total installed CAPEX,
plus the full OPEX, over 8 000 h/y; 2.0 t/h H₂ (16 000 t/y) and 18.124 t/h CO₂ captured
(144 960 t/y). This is the levelised proxy the rev-A file already carried, applied to both cases.

| | Before (rev A) | After (rev B) | Delta |
|---|---|---|---|
| Installed CAPEX | 339.30 MUSD | 360.86 MUSD | +21.56 |
| Annual capital charge | 34.56 MUSD/y | 36.75 MUSD/y | +2.19 |
| OPEX | 34.17 MUSD/y | 37.16 MUSD/y | +2.99 |
| Total annual cost | 68.72 MUSD/y | 73.91 MUSD/y | +5.19 |
| **OPEX per t H₂** | 2 135 USD/t | 2 322 USD/t | +187 |
| **Levelised per t H₂** | **4 295 USD/t** | **4 619 USD/t** | **+324 (+7.6 %)** |
| Levelised per kg H₂ | 4.295 USD/kg | 4.619 USD/kg | +0.324 |
| **OPEX per t CO₂ captured** | 235.7 USD/t | 256.3 USD/t | +20.6 |
| **Levelised per t CO₂ captured** | **474.1 USD/t** | **509.9 USD/t** | **+35.8** |

The OPEX delta, line by line:

| Line | MUSD/y | Basis |
|---|---|---|
| Auxiliary boiler fuel | 2.338 | 20.49 t/h at 2.14 GJ/t = 12.18 MW thermal, 0.90 efficiency, 13.53 MW NG at 6.0 USD/GJ = 389 606 GJ/y |
| Maintenance, added equipment | 0.113 | 4 % of the 2.81 MUSD added module cost (A09) |
| Maintenance, installed allowances | 0.224 | 2 % of the 11.21 MUSD of boiler, flare, detection, drum and convection-bank installed cost |
| Insurance and G&A | 0.216 | 1 % of the 21.56 MUSD delta (A10) |
| Detection maintenance and calibration | 0.100 | 46 detectors and an F&G panel |
| **Total** | **2.99** | |

The rev-A "flare, blowdown and consumables" allowance of 0.5 MUSD/y is **not** removed: it becomes
the operating cost of a costed flare package instead of a placeholder. The mol-sieve increment is
0.002 MUSD/y and is not carried.

Sensitivities that matter more than the class-4 band on the CAPEX:

| Case | Effect |
|---|---|
| Route the boiler flue into the amine train (A33) | 16.6 MW of fuel instead of 13.53 (+23 %), OPEX +0.54 MUSD/y, the **90 % capture held**: +34 USD/t H₂ |
| Carbon price on the vented boiler CO₂ (21 818 t/y) | 40 USD/t: +55 USD/t H₂; 80 USD/t: +109 USD/t H₂ |
| No convection coil credit — boiler carries all 28.23 t/h | fuel 13.53 → 18.65 MW, +0.88 MUSD/y: +55 USD/t H₂ |
| Class-4 band on the delta | CAPEX 354.4–371.6 MUSD, levelised 4 578–4 688 USD/t H₂ |

**The number to quote is 4 619 USD/t H₂ levelised, not 2 322 USD/t OPEX.** Rev A's 2 135 USD/t was
an OPEX-only figure and the report quoted 235.7 USD/t CO₂ beside it; the two were never comparable
to a hydrogen price. The levelised pair is (4 295, 474) before and (4 619, 510) after.

## 4. The consequence the cost case exposes: HAZ-53 is a capture problem, not a steam problem

The 28.23 t/h of LP reboiler steam cannot come from the flue gas. The convection section of a
48.3 MW fired reformer has about 12.8 MW available between 1050 °C and 160 °C (≈45 t/h of flue gas,
cp 1.15 kJ/kg/K), and 2.94 MW of that is already committed to closing the 8.943 MW energy gap with
E-103. The coil can take 4.60 MW (7.74 t/h); the other **20.49 t/h is fired**, 12.18 MW thermal,
**13.53 MW of natural gas that is not in the 48.286 MW budget**.

That fuel emits **21 818 t CO₂/y = 2.73 t/h**. Vented, the plant emits 4.74 t/h against 18.12 t/h
captured: **79.3 % overall capture, not 90.0 %**. Captured, it puts 2.73 t/h more CO₂ into the flue
amine, which needs 8.2 GJ/h more reboiler duty, which needs 2.5 MW more fuel: the loop closes at
**16.6 MW** of fuel (a 23 % larger boiler) and holds 90 %, at 34 USD/t H₂ more.

So the HAZOP's HAZ-53 finding is confirmed and quantified: **the 90 % claim cannot survive the LP
steam being fired, and the steam cannot be raised without firing it.** The route out is not a
cheaper boiler; it is one of (a) capture the boiler flue and accept 16.6 MW of gas, (b) take
the reboiler duty down the vendor range to 2.5 GJ/t and still be short, or (c) reopen the 75/25
split (A03). That is a basis change for the design team and its client, not a calculation.

## 5. What this table does not cost

1. **The schedule, in money.** Four extra engineering weeks (A06) and four on HAZOP close-out (A07)
   are inside the rev-A EPCM line; a 4-week EPCM extension is roughly 1.5–2 MUSD and is not in the
   delta.
2. **Everything else the HAZOP asks for:** 49 of the 59 rows carry an action that is a
   calculation, a vendor guarantee or scope owned by another group — the K-100 inlet compressor
   (HAZ-03), V-101/A-101 relief (HAZ-02), burner management (HAZ-15), the cause-and-effect matrix
   and ESD valves (HAZ-59), the gas analysers (HAZ-05, HAZ-30, HAZ-37), the store (HAZ-47) and the
   export-specification negotiation (HAZ-43). Only 10 rows are costed in §1.
3. **The reformer's furnace pricing** (R10), which is the largest single CAPEX uncertainty in the
   package.
4. **The relief case's disposal end** beyond the flare package: header hydraulics, back-pressure and
   the radiation contour are a calculation (HAZ-55) that the flare price only assumes.
5. **Working capital, escalation, owner's contingency beyond the 10 % already in the stack.** The
   levelised number carries none of them.

## 6. Evidence

| Claim | Value | Source |
|---|---|---|
| Installed CAPEX before | 339.30 MUSD | `process.topsides_facility_cost`, `model/field_results.json` `capex` |
| Installed CAPEX after | 360.86 MUSD | this table + `model/field_results.json` `capex_new` |
| Delta by item | 6.66 / 6.72 / 5.14 / 0.91 / 0.69 / 0.85 / 0.25 / 0.35 | `hazop_delta_capex.items` |
| New-item sizes | E-103 275 m², coil 250 m², LP coil 700 m², V-306 0.9 × 3.5 m, V-201 1.35 × 9.5 m | §1 basis column and `model/field_cost.py` |
| Boiler fuel | 13.53 MW, 389 606 GJ/y, 2.338 MUSD/y | A21, 20.49 t/h at 2.14 GJ/t ÷ 0.90 at 6 USD/GJ |
| Boiler CO₂ | 21 818 t/y, 2.73 t/h, capture 79.3 % | A32, 56 kg CO₂/GJ |
| Levelised before / after | 4 295 / 4 619 USD/t H₂ | CRF 0.101853 on 339.30 / 360.86 plus 34.17 / 37.16 |
| Cost per t CO₂ before / after | 474.1 / 509.9 USD/t | same annual cost ÷ 144 960 t/y |
| Schedule | 48 → 53 weeks, A22 on the zero-float path | [`report/schedule.md`](../report/schedule.md), `field_cost.py` schedule block |

All azoth ids behind the baseline are `partially_verified`; the new-item costs are class-4
estimates, and the allowances rest on vendor budget rates named in A22–A26. A partially verified
screening value and a class-4 estimate are evidence for a decision, not the decision.

**Provenance caveat, stated plainly.** `azoth_calc` was held in the session that wrote this table
(one calculation had run without an active plan, and opening a plan is the planner's step, not
this task's). The five new-item module costs are therefore **arithmetic on the package's own
`process.equipment_cost_estimate` outputs** — area^0.6 scaling from the waste-heat boiler, a weight
rate from the CO₂ dehydration vessel, volume^0.6 for V-201 — times its own installed/module ratio
3.4119, marked `derived` in `model/field_results.json`. `model/field_cost.py` re-issues the six
direct `process.equipment_cost_estimate` rows and the 16-row `process.topsides_facility_cost`; its
output governs if the two disagree, and the delta band already carries ±30/50 % for exactly this
kind of substitution.
