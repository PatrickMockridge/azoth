# AZ-FEED-09 — process close-out of the independent HAZOP findings

Rev B · 9 December 2026 · process group · owner of the rows below: **process**
Companion design files: `model/process_hmb.py`, `model/process_equipment.py`,
`model/hmb_results.json`, `model/equipment_results.json`, `model/feed09.toml`.
Basis updated: `hazop/basis.md` (four stale stream rows + key equipment + energy paragraph).

This note records, row by row, what was changed in the design, what was recomputed, whether the
row is closed or carried, and why. It does **not** re-issue the HAZOP; the worksheet and report
stand as issued. Every number below is either an azoth result (id given), arithmetic on one, or a
labelled assumption (A-24…A-29 in `model/equipment_results.json`).

## 1. Disposition table

| HAZ id | Change made | Recomputed number (calc_id / basis) | Disposition | Why |
|---|---|---|---|---|
| **HAZ-13** | E-103 feed/effluent exchanger added to the equipment table and the balance; convection-section feed coil E-106, reaction-steam coil E-108 and LP reboiler coil E-107 added; feed tube inlet raised from 400 °C to 550 °C (A-25); E-101 corrected from 12.17 MW to the heat the effluent actually holds; fired duty redefined as the island balance at η = 0.90 (A-28, replacing A-08's 0.80). | E-103 3.665 MW (effluent 850→650 °C, feed 227→498 °C, approach 152 K); E-106 0.709 MW; E-108 6.672 MW (10.17 t/h); E-107 17.830 MW (28.2 t/h at 2.5 bara); radiant 22.471 MW; **fired duty 52.981 MW** vs the frozen 36.973 MW; **total demand 56.462 MW vs 48.286 MW → margin −8.176 MW**. Calc: `process.heat_exchanger` / `process.heater` (calls recorded in `equipment_results.azoth_pending`), cp A-24 and IF97 A-26 arithmetic in `process_hmb.reformer_island()`. | **Carried — basis change required** | The integration is real but smaller than the 8.9 MW the basis hoped for. The effluent releases only **9.163 MW between 850 °C and the 350 °C HTS inlet**, against E-101's 12.17 MW claim — so 6.672 MW of the reaction steam must be fired in E-108, not recovered. E-103 adds 3.665 MW of genuine credit and the fired duty falls from 36.973 to 33.170 MW **excluding** the reboiler coil; charging the 28.2 t/h LP steam to the same furnace (19.81 MW of fuel) then takes it to 52.981 MW. The residual is −8.176 MW: the 90 % / 2.0 t/h combination still does not close at 100 MW. |
| **HAZ-18** | Flue load and duty recalculated at 9.21 kPa dry and 75.66 % removal; the PSA recovery band and the methane-slip sensitivity computed; the row's stated mechanism corrected. | Flue 8.274 t/h = 52.22 mol/s; removal 6.260 t/h (75.66 %); captured 18.123 t/h; emitted 2.014 t/h. At the 0.913 recovery that holds 2.0 t/h the flue load is **8.456 t/h (+2.2 %)**; at 0.85 it **falls to 7.539 t/h** even as the product falls 6.9 %. Methane slip +10 % at constant gross: 8.268 t/h. Calc: `derived` on `process.gibbs_reactor` + `eos.pt_flash`; `hmb_results.psa_recovery_band`, `.flue_sensitivity`. | **Closed** (calculation); mechanism corrected | The flue CO₂ is set by the **total carbon input and the syngas-amine removal**, not by the methane slip: the slip only moves carbon between the tail gas and the fuel NG, both of which are burnt. A poorer PSA recovery raises the tail-gas LHV, lowers the NG makeup, and lowers the flue load — the opposite of the row's stated consequence. The correct load driver is a **higher** recovery (needed for 2.0 t/h), which raises the load to 8.456 t/h. |
| **HAZ-30** | Flue solvent pumps P-102 A/B added to the equipment table; circulation and duty calculated for 75.66 % removal at 9.21 kPa. | Minimum circulation 143.4 m³/h, design **172.1 m³/h** (6.260 t/h CO₂, 30 wt % MEA, 4.96 kmol/m³, Δloading 0.20, 1.2 factor, A-29); P-102 2 × 100 % at 60 m, 0.12 MW. T-104 duty 6.895 MW at 3.0 GJ/t. Calc: `hydraulics.pump_power`; `hmb_results.amine_duty.solvent_circulation`. | **Closed** (process part) — trip/analyser carried | The flue circulation and its pump duty now exist and are in the table. The low-flow trip and the stack CO₂ analyser remain E&I/safety actions on the row and are carried, not closed here. |
| **HAZ-34** | Flue and total reboiler duty computed at 3.0 and 4.0 GJ/t and carried into the energy balance; LP steam flow at 2.5 bara for each. | Flue **6.895 MW** (3.0) / **9.193 MW** (4.0); total **16.781 / 22.374 MW**; steam at 2.5 bara **27.70 / 36.92 t/h**; coil 17.51 / 23.34 MW. Closure at 4.0 GJ/t: **−14.311 MW**; at 2.5 GJ/t: **−4.582 MW** (vs −8.176 at 3.0). Calc: `derived` on the CO₂ balance; `hmb_results.closure_by_amine_duty`. | **Closed** (calculation) — vendor kinetics carried | At 9.21 kPa the specific duty belongs at the top of the vendor range, and at 4.0 GJ/t the closure is 14.3 MW short. The 90 % case is now shown to fail on steam anywhere in the vendor range, which is what the row asked to demonstrate. |
| **HAZ-53** | Convection-section LP steam coil E-107 sized and added to the table; the flue-gas check run against the heat the 0.80 efficiency did not claim. | Coil **17.830 MW** for 28.2 t/h at 2.5 bara (BFW 105 °C, IF97 2276.2 kJ/kg); exact demand 27.70 t/h / 17.51 MW. Wet flue holds **20.919 MW** between 1000 °C and a 150 °C stack at 48.286 MW fuel (`process.heater`, `flue_1273_423`, partially_verified, 0 warnings) → **22.952 MW** at the 52.981 MW fired duty vs a **25.212 MW** convection demand. Against the frozen 0.80 the unclaimed stack loss is 7.395 MW, of which only **5.16 MW** is recoverable down to 150 °C. | **Closed** — with a stated shortfall carried | The coil is *not* free: only 5.16 MW of the 17.83 MW sits inside the flue heat the 0.80 did not claim (the rest of that 20 % is the unavoidable stack enthalpy at 150 °C), and in the rev B furnace the convection section is **2.259 MW (2.6 t/h)** short of the three coils at a 150 °C stack. The residual needs an auxiliary package boiler (~2.26 MW steam, ~2.5 MW fuel, closure −10.68 MW) or a hotter stack; that boiler is carried, not in the table yet. |
| **HAZ-38** | PSA recovery band computed against the 302.0075 mol/s H₂ feed; the product, tail-gas LHV, NG makeup and flue load at each recovery; the guarantee band that holds 2.0 t/h derived. | Product **1.863 t/h at 0.85** (−6.9 %), **1.973 t/h at 0.90** (−1.4 %), **2.017 t/h at 0.92** (+0.8 %). **2.0 t/h needs recovery ≥ 0.9124**, so the holding band is **[0.9124, 0.92]** — the top third of the vendor range. (The brief's 2.014 t/h at 0.92 differs by 0.1 %: 302.0075 mol/s × 2.016 g/mol gives 2.0166, and no other number in the package reproduces 2.014.) Calc: `derived` on `process.gibbs_reactor` + PSA split; `hmb_results.psa_recovery_band`. | **Carried — basis change required** | 2.0 t/h is not achieved anywhere in the vendor range at the 0.90 guarantee; it needs a guarantee of ≥ 0.913, or the basis must freeze the product at **1.97 t/h** (stated −1.4 %). At 0.913 the tail-gas LHV falls to 22.38 MW and the flue load rises to 8.456 t/h. |
| **HAZ-21** (defect) | Condensate unit error corrected in `hmb_results.json`. | **8.722 t/h** = 134.46 mol/s × 18.015 g/mol × 3.6e-3; the value 2.4222 was the kg/s figure with a t/h label (the t/h factor is 3.6, not 3.6e-3). Calc: `derived` on `eos.pt_flash`. | **Closed** | The basis (8 721 kg/h) and the drum (8.82 m³/h) both agree with 8.722 t/h. No balance moves. |
| **C2 — K-101 interstage** | Equipment table and flowsheet corrected. | **31 → 46.915 → 71 bara** (was 45.8); duty 0.852 MW (`core_h2_results`), 0.870 MW in the frozen budget (−2 %). | **Closed** | `core_h2_results` finds the least-power split at 46.915 bara (45.83 costs 0.02 % more); the datasheet now carries the calculation's number. |
| **C3 / I2 — CO₂ compression** | Three values collapsed to one. | **1.611 MW** = 0.436189 + 0.422078 + 0.403140 + 0.349604 (`process.compressor` ×4, 1.9→5.25→14.5→40.1→111 bara, 78 %, PR cubic): **0.320 MJ/kg**. Withdrawn: **1.815 MW** (field_results, one stage ×4, the ideal-gas stage work 0.361 MJ/kg, +13 %) and **3.50 MW** (vendor 0.19 kWh/kg = 0.684 MJ/kg, 2.1× the azoth result, ignores Z → 0.26). | **Closed** | The real-gas work is *below* the ideal-gas four-stage estimate (0.320 vs 0.352 MJ/kg at η 0.78), which is the correct direction above 40 bara where Z falls to 0.26. Effect on the closure: +0.20 MW if 1.815 is taken; the 3.50 is not tenable. |
| **TRACEABILITY §4 — four stale stream rows** | `hazop/basis.md` stream table corrected. | Reformer feed **24 050 kg/h** (was 22 000); LTS outlet **1 847 kmol/h** (was 1 918 — that was the SMR outlet); syngas to amine **1 434 kmol/h** (was 1 383); PSA feed **1 164 kmol/h** (was 1 224). Anchors: `hmb` claims (532.7346 / 513.1141 / 398.28 / 323.4 mol/s). | **Closed** | Transcription slips: none changes a node boundary, a relief load or a duty, but the HAZOP's own table now agrees with the JSON it cites. |
| **I4 — flowsheet tags** | `model/feed09.toml` retagged to the frozen table. | K-101 is the H₂ product compressor (was the PSA feed compressor); K-201…K-204 the CO₂ train (was K-103); E-102 the process-gas cooler, E-104 the HTS/LTS intercooler, E-105 the trim cooler (was E-105 as the process cooler, E-104 as an unlisted cooler); E-103 the feed/effluent exchanger, E-101 the waste-heat boiler (was E-101 as the feed preheater); E-106/E-107/E-108 the convection coils; V-201 and the four intercoolers added. | **Closed** | The PFD, the equipment table and the flowsheet now use one tag set, which is the precondition for the DEXPI exchange. Two bindings are declared in the file header rather than solved (E-103's two legs; the coils' steam leaving as duty). |
| **HAZ-12** (E-103 design basis) | E-103 added with design P/T and material. | 3.665 MW; 30 barg / 600 °C metal; 316L tubes / CS + CA shell; hot side 850→650 °C, cold side 227→498 °C, approach 152 K. | **Carried** | The exchanger is in the table with its design basis, but the **tube-leak case in both directions** (syngas into steam, steam into feed) is not analysed. It needs a leak-rate and relief/consequence study, not a heat balance. |
| **New finding — E-101 over-claim** (part of HAZ-13) | E-101 duty corrected and the reaction steam split. | E-101 **5.498 MW → 8.38 t/h**; E-108 **6.672 MW → 10.17 t/h**; total 18.55 t/h. The effluent holds **9.163 MW** above the 350 °C HTS inlet; the rev A 12.17 MW was **3.0 MW more than exists**. | **Closed** | The rev A waste-heat boiler raised the whole reaction steam from a stream that cannot supply it above the HTS inlet temperature; the balance is now raised in the convection section and is paid for in the fired duty. |
| **HAZ-03** (K-100) | K-100 recorded in the equipment table as conditional, not installed. | No duty; required only if the gate pressure is below 25 bara. | **Carried — out of this tranche** | Recorded so the table no longer silently omits a unit the basis makes conditional; the contractual gate pressure is a requirement the design team must obtain. Its power, cost and relief case are not in this tranche. |

## 2. Revised energy closure

All in MW. η = 0.90 on the absorbed duty (A-28: 150 °C stack 6.05 %, casing 2 %, margin 1.95 %);
the frozen A-08 was 0.80 on a cold-feed duty that carried no LP steam.

| Line | Frozen (rev A) | Rev B (with integration) | Basis |
|---|---|---|---|
| Reformer process duty (298 K gas → 1123 K) | 29.578 | 29.578 | `process.heater` + hand reaction terms |
| Feed preheat to the 823.15 K tube inlet | inside the 29.578 | 7.107 | A-24 cp 35.5 J/mol/K |
| **Radiant (tube) duty** | **29.578** | **22.471** | 29.578 − 7.107 |
| E-106 convection feed coil | – | 0.709 | A-24 |
| E-108 convection reaction-steam coil | – | 6.672 | 12.170 − E-101 |
| E-107 convection LP reboiler-steam coil | – | 17.830 | 28.2 t/h at 2.5 bara, A-26 |
| **Furnace absorbed** | **29.578** | **47.683** | sum of the four |
| Fired efficiency | 0.80 | 0.90 | A-08 → A-28 |
| **Fired duty** | **36.973** | **52.981** | absorbed / η |
| Amine reboilers | 16.775 (no source) | 0 (inside E-107 above) | – |
| H₂ compression | 0.870 | 0.870 | frozen basis (`core_h2` 0.852) |
| CO₂ compression | 1.611 / 1.815 / 3.50 | **1.611** | `process.compressor` ×4 |
| BFW / pumps / BOP | 1.000 | 1.000 | A-19 |
| **Total demand** | **57.229** | **56.462** | |
| Gross budget (25.0 net + 23.286 tail gas) | 48.286 | 48.286 | frozen A-03 |
| **Margin** | **−8.943** | **−8.176** | |

Effluent recovered: **9.163 MW** (E-103 3.665 + E-101 5.498), against 12.170 MW claimed in rev A.
The fired duty **excluding** the LP coil is **33.170 MW** — 3.80 MW below the frozen 36.973 MW — so
the integration does work on the reformer; it is the reboiler steam that consumes the gain
(19.81 MW of fuel for 17.83 MW of coil at η 0.90).

Sensitivities (same island, amine specific duty varied):

| Amine duty | LP coil (MW) | Fired duty (MW) | Total (MW) | Margin (MW) |
|---|---|---|---|---|
| 2.5 GJ/t | 14.595 | 49.387 | 52.868 | −4.582 |
| 3.0 GJ/t | 17.830 | 52.981 | 56.462 | −8.176 |
| 4.0 GJ/t | 23.352 | 59.116 | 62.597 | −14.311 |

**Flue check.** The wet flue holds **20.919 MW** between 1000 °C and 150 °C at 48.286 MW fuel
(`process.heater`, `flue_1273_423`); at the rev B fired duty that is **22.952 MW** against a
**25.212 MW** convection demand. The convection section is **2.259 MW (2.6 t/h of LP steam)** short
at a 150 °C stack. With an auxiliary package boiler for that balance the closure becomes
**−10.68 MW**; the boiler is not yet in the equipment table.

**HAZ-53 derivation — what the 0.80 did not claim.** At the frozen 36.973 MW fired duty the flue is
707.4 × 36.973/48.286 = 541.7 mol/s and, at cp 30.6 J/mol/K (A-24), holds 16.58 kW/K. The 20 % the
0.80 charged as loss is 7.395 MW, which is the flue's enthalpy above ambient at a **734 K (461 °C)**
stack — the "unclaimed" heat. Cooling that flue to a 150 °C stack releases
16.58 × (734 − 423) = **5.16 MW**, so at most 5.16 of the coil's 17.83 MW is free; the other
12.67 MW is new fuel (14.1 MW at η 0.90), and at the rev B firing the convection section can hold
only 15.58 MW of the coil anyway (2.26 MW short). The coil is therefore a **partial** source, and the
balance is carried as an auxiliary boiler.

## 3. Residual shortfall and the required basis change

**Residual: 8.18 MW at 3.0 GJ/t** (4.58 MW at the optimistic 2.5 GJ/t, 14.31 MW at 4.0 GJ/t;
10.68 MW if the 2.26 MW of LP steam outside the flue heat is put on an auxiliary boiler).

Required basis change (the row cannot be closed inside the frozen basis):

- **net fuel/utility 25.0 → 33.2 MW** — gross 48.286 → 56.46 MW, total NG 100 → 108.2 MW — holds
  2.0 t/h and 90 % capture; or
- hold 100 MW total and accept **~1.82 t/h** (−9 %) or capture below 90 %; or
- reduce the reboiler specific duty to 2.5 GJ/t *and* accept the remaining 4.58 MW.

The 90 % capture / 2.0 t/h combination is **not achievable at 100 MW** on this equipment list. That
is the same conclusion as the HAZOP, now with the integration modelled rather than assumed: the
integration is worth 3.8 MW on the reformer, not the 8.9 MW the closure needs.

## 4. Defects fixed (before → after)

| Item | Before | After |
|---|---|---|
| `hmb_results.claims[5]` condensate | 2.4222 t/h | 8.722 t/h (kg/s value was mislabelled) |
| `equipment_results` K-101 interstage | 45.8 bara | 46.915 bara |
| CO₂ compression | 1.611 / 1.815 / 3.50 MW | 1.611 MW (one value, evidence in §1) |
| `hazop/basis.md` reformer feed | 22 000 kg/h | 24 050 kg/h |
| `hazop/basis.md` LTS outlet | 1 918 kmol/h | 1 847 kmol/h |
| `hazop/basis.md` syngas to amine | 1 383 kmol/h | 1 434 kmol/h |
| `hazop/basis.md` PSA feed | 1 224 kmol/h | 1 164 kmol/h |
| `feed09.toml` tags | K-101 PSA feed comp., K-104 H₂ comp., K-103 CO₂, E-101 feed preheat, E-103 WHB, E-105 process cooler | K-101 H₂ comp., K-201…K-204 CO₂, E-101 WHB, E-103 feed/effluent, E-102 process cooler, E-104 HTS/LTS intercooler, E-105 trim cooler, E-106/E-107/E-108 convection coils |
| `hmb_results.energy_closure` rev 2 statement | "implied 27.14 MW … closed and self-consistent" | withdrawn: the fired duty is the island balance (52.981 MW), and the closure is −8.176 MW |

## 5. Provenance of the numbers in this note

- **Recorded azoth results used unchanged**: `process.gibbs_reactor` (SMR/HTS/LTS, partially_verified,
  8 RANGE_CHECK_SKIPPED each), `eos.pt_flash` (knockout), `process.compressor` ×4 (CO₂ stages,
  partially_verified, 2 RANGE_CHECK_SKIPPED each), `eos.co2_srk_density`, `hydraulics.pump_power`.
- **New azoth result recorded in this tranche**: `process.heater` on the wet flue gas
  (707.4 mol/s, N₂ 0.7139 / O₂ 0.0243 / CO₂ 0.0738 / H₂O 0.188, 1.05 bar, 1273.15 → 423.15 K) =
  **20.919 MW**, partially_verified, **0 warnings** (provenance spec `515b9f7d58a1`, rust
  `294fc32ec8c6`). It is the ceiling on the convection-section duty and the HAZ-53 evidence.
- **New calls specified but not executed here**: `process.heat_exchanger` for E-103,
  `process.heater` for E-101, `eos.water_phase` for the four steam states. Their exact inputs are in
  `equipment_results.azoth_pending` and they are called by `process_hmb.azoth_crosscheck()` on the
  next script run. The reviewed values in the JSON are cp/IF97 arithmetic (A-24/A-26), stated as
  such; **a re-run is the verification, not a repeat of a stored one.**
- **Assumptions added**: A-24 mean cp values, A-25 550 °C tube inlet, A-26 IF97 steam enthalpies,
  A-27 500 K mixer outlet, A-28 η 0.90, A-29 flue circulation basis. A-08 (0.80) is superseded and
  kept for traceability.

## 6. Files written and how to reproduce

| File | What changed |
|---|---|
| `model/process_hmb.py` | rev B: island balance (`reformer_island`), closure by amine duty, PSA recovery band, flue sensitivity, corrected condensate, single CO₂ value, `azoth_crosscheck()` for the pending calls |
| `model/process_equipment.py` | rev B: E-103/E-104/E-106/E-107/E-108 rows, E-101 corrected, K-101 46.915, P-102 added, K-100 conditional, one CO₂ value, rev B energy verdict |
| `model/hmb_results.json` | rev 3: condensate 8.722, `reformer_island`, `closure_by_amine_duty`, `psa_recovery_band`, `flue_sensitivity`, revised `energy_closure`, E-101/flue evidence |
| `model/equipment_results.json` | rev 2: equipment table, claims, energy verdict, CO₂ train single value, `azoth_pending` |
| `model/feed09.toml` | retagged to the frozen equipment table; convection coils and the four-stage CO₂ train added |
| `hazop/basis.md` | four stale stream rows, key equipment (E-103/E-104/E-106/E-107/E-108, E-101 duty), energy paragraph |
| `hazop/design_changes_process.md` | this note |

```
python case-studies/azoth-feed-09/model/process_hmb.py --json     # rewrites the computed block
python case-studies/azoth-feed-09/model/process_equipment.py      # rewrites equipment_results.json
```

Both scripts must be run from the repository root with the azoth bridge available; they fail loudly
if a Gibbs stage does not converge. The `--json` run also replaces the cp estimates with the azoth
values for E-103, E-101 and the steam states in `computed.azoth_crosscheck` — read the diff before
re-issuing any number above.
