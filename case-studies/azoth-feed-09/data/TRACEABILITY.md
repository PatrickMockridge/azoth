# AZ-FEED-09 — traceability and contradiction register

Rev B · 9 December 2026 · prepared while assembling the workbook and the drawings

> **Rev B note (process HAZOP close-out).** C1 (condensate unit), C2 (K-101 interstage), I2/C3
> (three CO₂ compression values) and §4 (four stale stream rows) are **fixed** in
> `model/hmb_results.json`, `model/equipment_results.json`, `model/feed09.toml` and
> `hazop/basis.md`; C5 (relief device split) and C6 (PSA not critical) are fixed in
> `report/AZ-FEED-09-Report.md` §6 and §7; the rev B numbers and the row-by-row dispositions are in
> `hazop/design_changes_process.md`. The rows below are kept as issued for the HAZOP record —
> read them as the rev A state, not as open contradictions. E-103 is now in the key-equipment
> table (I5 closed), and `feed09.toml` uses the frozen tag set (I4 closed).

This note records how the workbook traces, and every place where the report
(`report/AZ-FEED-09-Report.md`), the frozen basis (`hazop/basis.md`) or one JSON file
disagrees with another. **Nothing has been silently reconciled**: where two numbers are on
record the workbook shows both with their JSON paths, and this file says which one a later
gate must settle.

## 1. How the workbook traces

- Every discipline sheet copies its values from `model/*_results.json`; each row carries the
  file and the JSON path, and the `calc_id`, `verification`, `skipped_checks` and `warnings`
  that the JSON itself carries.
- The **Calculations** sheet has one row per JSON object that contains a `calc_id`: file,
  JSON path, claim, value, unit, calc_id, verification, skipped checks, warnings, inputs,
  outputs and the script that produced it. Rows whose `calc_id` is null are not dropped from
  the package: they stay on their discipline sheet and are marked `(none)`.
- The **Basis** sheet is `model/feed09_basis.json`, the frozen interface basis. It is a basis,
  not a calculation, and carries no `calc_id` by nature; that is stated on the sheet.
- The **Schedule** sheet is parsed from `report/schedule.md` (the task-5 deliverable). It is
  not an azoth calculation, has no `calc_id`, and none is invented for it.

## 2. Contradictions between the report/basis and the JSON

**C1 — Condensate flow: a unit error in the evidence file.**
`hmb_results.json` `claims[5] "Condensate flow"` gives **value 2.4222, unit "t/h"**. The same
row's note computes "134.46 mol/s x 18.015 x 3.6e-3 = 2.422 t/h", which is the error: mol/s ×
g/mol × 3.6e-3 is **t/h only if the factor is 3.6**, and 3.6e-3 gives kg/s. The physical value is
134.46 × 18.015 = 2 422 g/s = **2.422 kg/s = 8.72 t/h**, which is what report §3 ("8.72 t/h of
condensate") and `hazop/basis.md` ("8 721 kg/h") both state. **The report and basis are right;
the JSON row's unit label is wrong.** No balance is affected (the mole flow is correct). The
workbook keeps the JSON value and flags it in the Note column.

**C2 — H₂ interstage pressure: a stale row in the equipment table.**
`equipment_results.json` K-101 says "31 -> 45.8 -> 71 bara". `core_h2_results.json` finds the
least-power interstage at **46.915 bara** (45.83 bara costs 0.02 % more; both are 0.852 MW), and
`hazop/basis.md` and report §3 use **46.9 bara**. The report agrees with the calculation; the
equipment row still carries the notebook's 45.8. Cosmetic on the duty, but the datasheet should
carry 46.9.

**C3 — §1 energy arithmetic mixes two accounting routes.**
Report §1: "The amine reboilers take 16.78 MW, compression 2.5 MW and BOP about 1 MW, leaving
27.1 MW". Those figures give 48.29 − 16.78 − 2.5 − 1.0 = **28.0 MW**, not 27.1 MW. The 27.1 MW
is `hmb_results.json energy_closure` = 48.286 − 16.781 − **4.37** (compression at the VENDOR
3.50 MW CO₂ duty, no BOP). Against the reported "about 9 MW short" the two routes are 9.0 MW
(28.0 available) and 9.8 MW (27.1 available) — the conclusion survives, the sentence does not.
The workbook shows both: `HMB / energy_closure` and `EQUIP / energy_verdict`.

**C4 — "18.6–22.4 MW steam" in risk R2 is not traceable.**
At 3.5–4.0 GJ/t on the 20.137 t/h entering both absorbers the band is **19.6–22.4 MW**
(`hmb_results.json reformer_duty.reboiler_mw_at_gj_per_t` gives 22.367 at 4.0; 3.5 GJ/t gives
19.58). 18.6 MW implies 3.33 GJ/t, which is inside the vendor range but is not the quoted band.

**C5 — §6 merges two different relief devices.**
"fire-governed (0.78 kg/s) … K orifice 1.84 in², set 2.5 bara" is
`relief_results.json` V-305 — a 1.7 bara CO₂ compressor suction drum. "needs a
dense-phase-qualified device" is `consequence_results.json` X-301 — 134.2 bara, 840 kg/m³,
Z 0.307, κ 14.3. Both rows exist and both are right; **as written the sentence implies one
device at 2.5 bara is dense-phase-qualified**, which it is not. `hazop/basis.md` repeats the
confusion by giving V-305 a 50 barg design pressure and a 2.5 bara set pressure. The relief
table needs the dense-phase device split out as its own tag before HAZOP issue.

**C6 — §7 puts the PSA package on the critical path.**
`report/schedule.md` marks A03 (PSA package) `critical = no`; the critical path is
A01→A06→A10→A11→A12→A18→A19→A20, *fed* by A02 (reformer tubes/catalyst) and A04 (CO₂
compressor). The PSA is long-lead but not critical. Report §7 says "critical path through
reformer tubes/catalyst, PSA and the CO₂ compressor".

**C7 — §9's "partially_verified throughout" is not true of every row.**
`pvt_results.json` itself says `hydraulics.darcy_weisbach is source_needed`; its C11/C12/C14/C15
are `hand_screen_no_calc_id`; the equipment sizes are `hand basis` or `vendor guarantee`; the
field costs are `hand basis`. The workbook's Calculations sheet prints each row's own status, so
the package is honest even though the sentence is not. Recommend: "every azoth result is
partially_verified or better; hand-basis and source_needed rows are labelled in the workbook".

**C8 (rounding, no action) — NG flow 7.407 vs 7.408 t/h.**
Report §2/§9 say 7.407 t/h; `feed09_basis.json` has 7 408 kg/h and `hmb fuel_balance` has
7.408. 1 kg/h is rounding of 2.0578 kg/s.

## 3. Inconsistencies between JSON files (both shown in the workbook)

**I1 — LP reboiler steam 28.23 vs 28.8 t/h.** `hmb amine_duty.steam_t_per_h` = 28.23 t/h at
2.14 GJ/t; `equipment utilities.amine_reboiler_lp_steam_t_per_h` = 28.8 t/h (2.10 GJ/t implied).
2 % apart; the hmb figure is the one consistent with 16.781 MW at the stated latent heat.

**I2 — CO₂ compression 1.611 MW (azoth) vs 3.50 MW (vendor).** `equipment co2_train` and the
hmb claims use 1.611 MW from `process.compressor`; `hmb energy_closure.compression_basis` uses
"~3.50 MW (VENDOR, ~0.19 kWh/kg)". Both are recorded and both leave a shortfall; the reformer
residual differs by 0.9 MW accordingly. azoth's 1.611 MW is the screening number; the
3.5–4.5 MW bracket is the industry rule of thumb that ignores Z falling to 0.26.

**I3 — three "reformer fuel" numbers, all correct, not interchangeable.**
2.739 t/h = the all-NG equivalent of 37.0 MW fired (`equipment claims`); 1.014 t/h = the NG
makeup to the reformer after the tail-gas credit (`equipment reformer_duty.ng_to_reformer`);
1.852 t/h = the whole 25 MW fuel NG, reformer plus utilities (`hmb fuel_balance.fuel_ng_t_per_h`).
Quote one with its definition.

**I4 — `model/feed09.toml` does not use the frozen equipment tags.**
The flowsheet uses K-101 as the PSA feed compressor, K-104 as the H₂ product compressor and
K-103 as the CO₂ compressor, with E-103/E-104/E-105 as coolers. `hazop/basis.md` and
`equipment_results.json` use K-101 as the H₂ product compressor, K-201…K-204 for the CO₂ train
and E-101/E-102/E-105 as the waste-heat boiler, process cooler and trim cooler. The flowsheet's
own header says task-7's table was not available when it was written. **This must be reconciled
before the DEXPI exchange is issued** (see `drawings/DEXPI-NOTE.md`). The PFD in this package
uses the frozen equipment-table tags.

**I5 — E-103 is in node 2 but not in the equipment table.** HAZOP node 2 lists "E-103
feed/effluent" and `feed09.toml` has it; the frozen key-equipment table does not. It is drawn on
the PFD with a note.

## 4. The HAZOP basis stream table (hazop/basis.md) has three stale rows

The table at `hazop/basis.md` §"Material and heat balance that the nodes sit on" does not agree
with `hmb_results.json` on four entries. It is a frozen HAZOP document, so it is reported here
rather than edited. The JSON values are the ones the workbook carries.

| Row | basis.md | JSON-anchored value | Where |
|---|---|---|---|
| Reformer feed, mass | 22 000 kg/h | 24 050 kg/h = 5.50 t/h CH₄-equiv + 18.55 t/h steam | `hmb` claims "Reformer feed" and `equipment utilities.reaction_steam_t_per_h` |
| LTS outlet to knockout | 1 918 kmol/h | 1 847 kmol/h (513.11 mol/s) | `hmb` claims "LTS equilibrium outlet"; 1 918 is the *SMR* outlet (532.73 mol/s) |
| Syngas to amine | 1 383 kmol/h | 1 434 kmol/h (398.28 mol/s) | `hmb` claims "Dry syngas to the syngas amine / PSA" |
| PSA feed (dry, CO₂-free) | 1 224 kmol/h | 1 164 kmol/h (323.4 mol/s = 398.28 − 74.88 CO₂) | same claim |

None of these changes a node boundary, a relief load or a duty; they are transcription slips in
a table the HAZOP will read. The report itself quotes mol/s from the JSON and is unaffected.

## 5. What could not be traced

| Item | Where | Why |
|---|---|---|
| 18.6 MW (lower bound of the R2 steam band) | report §8 R2 | no JSON row produces it (see C4) |
| "dense-phase-qualified device" for a 2.5 bara PSV | report §6 | the supporting row is a different device (see C5) |
| Schedule weeks and activities | report/schedule.md | markdown deliverable, not an azoth calculation |
| PSA recovery 90 %, amine 3.0 GJ/t, CO₂ 0.19 kWh/kg, fired efficiency 0.80 | several | VENDOR / ASSUMPTION, labelled as such in the JSON |
