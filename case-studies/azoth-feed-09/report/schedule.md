# AZ-FEED-09 — FEED-to-energisation schedule (Q6, Rev B after the HAZOP)

**Rev B · screening · not for construction.** 53-week plan from design freeze to handover for the
100 MW SMR + 90 % capture blue-hydrogen plant on the north-east Scotland site. Week 0 is the FEED
design freeze; **week 53 is handover**. Rev A was 48 weeks over 20 activities (`report/schedule.md`
rev A, superseded here); Rev B adds the 11 activities the independent HAZOP
([`hazop/report.md`](../hazop/report.md), [`hazop/worksheet.json`](../hazop/worksheet.json)) makes
necessary and extends four of the rev-A activities (A02, A06, A07, A19).

Durations are calendar weeks and include the vendor's own lead time where the activity is a
package. `start_week` and `duration_weeks` are the fields to plot; `total_float_weeks` is the
backward-pass result on the same network.

**Method.** The 20 rev-A activities keep their durations and their overlaps; the overlaps are
back-fitted as start-to-start and finish-to-start lags so the same code reproduces the frozen
48 weeks exactly (verification row V1). The new activities carry a declared duration and lead
time. Float is computed, not asserted, and the HAZOP items that end up with float are listed so
the next plan does not treat them as free.

## Activity table

`lag` is weeks from the predecessor's start (SS) or finish (FS). A negative lag is the overlap the
frozen plan already carries.

| id | activity | start wk | dur wk | finish wk | pred (kind, lag) | float | rev |
|---|---|---|---|---|---|---|---|
| A01 | FEED close-out and design freeze (P&IDs, datasheets, line list) | 0 | 4 | 4 | — | 0 | |
| A02 | Long-lead PO: reformer tubes, manifolds, catalyst **+ convection bank and E-103 scope** | 2 | 6 | 8 | A01 (SS, +2) | 0 | **extended 4→6** |
| A03 | Long-lead PO: PSA package (22-week lead) | 2 | 4 | 6 | A01 (SS, +2) | 47 | |
| A04 | Long-lead PO: CO2 compressor train, 4 stages (26-week lead) | 2 | 4 | 6 | A01 (SS, +2) | 10 | |
| A05 | Long-lead PO: syngas and flue-gas amine packages (24-week lead) | 2 | 4 | 6 | A01 (SS, +2) | 47 | |
| A06 | Detailed engineering: civil, structural, piping, E&I (8 new packages) | 4 | 20 | 24 | A01 (FS, 0), A30 (FF, 0) | 0 | **extended 16→20** |
| A07 | HAZOP, LOPA and SIL assignment (10 nodes) and the 12 basis-invalidating actions | 8 | 8 | 16 | A01 (FS, +4) | 37 | **extended 4→8** |
| A08 | Environmental permit application (SEPA) and COMAH notification | 4 | 12 | 16 | A01 (FS, 0) | 4 | |
| A09 | PSR notification, H2 and CO2 pipeline design and route survey | 6 | 18 | 24 | A01 (FS, +2) | 9 | |
| A10 | Civil works, piling and foundations | 20 | 12 | 32 | A06 (FS, −4), A08 (FS, 0) | 0 | |
| A11 | Steel erection and equipment setting (reformer, columns, PSA) | 30 | 10 | 40 | A10 (FS, −2), A22 (FS, −4), A24 (FS, −4) | 0 | |
| A12 | Piping erection and mechanical completion | 34 | 10 | 44 | A11 (SS, +4), A21 (FS, −6) | 0 | |
| A13 | E&I installation, loop checks and function testing | 38 | 8 | 46 | A11 (SS, +8) | 0 | |
| A14 | Vendor commissioning: reformer, shift, amine, PSA | 40 | 8 | 48 | A12 (SS, +6) | 0 | |
| A15 | CO2 compressor and H2 compressor run-in (API 617 checks) | 42 | 6 | 48 | A12 (SS, +8), A04 (FS, +26), A26 (FS, −8), A27 (FS, −8) | 0 | |
| A16 | CO2 export pipeline tie-in and dense-phase readiness | 36 | 8 | 44 | A09 (FS, +12) | 9 | |
| A17 | Nitrogen leak test, drying, inerting and gas freeing | 44 | 4 | 48 | A12 (FS, 0), A13 (FS, −2), A23 (FS, 0), A28 (FS, 0) | 0 | |
| A18 | First gas, reformer heat-up and catalyst reduction/activation | 45 | 3 | 48 | A14 (FS, −3), A17 (FS, −3) | 0 | |
| A19 | Energisation, performance test at 2.0 t/h, 90 % capture and the LP steam balance | 48 | 3 | 51 | A15 (FS, 0), A18 (FS, 0) | 0 | **extended 2→3** |
| A20 | Handover, punch-list close-out and ramp-up | 51 | 2 | 53 | A19 (FS, 0) | 0 | |
| **A21** | **E-103 feed/effluent exchanger: PO and fabrication (30-week lead)** | 8 | 30 | 38 | A01 (FS, +4) | 2 | **new** |
| **A22** | **Reformer convection bank + LP steam coil: vendor redesign and delivery (26 weeks)** | 8 | 26 | 34 | A02 (FS, 0) | 0 | **new** |
| **A23** | **Auxiliary boiler package: PO and delivery (22 weeks)** | 8 | 22 | 30 | A01 (FS, +4) | 14 | **new** |
| **A24** | **V-306 knockout drum: fabrication and delivery (16 weeks)** | 10 | 16 | 26 | A01 (FS, +6) | 8 | **new** |
| **A25** | **Flare package: vendor design, fabrication and delivery (24 weeks)** | 10 | 24 | 34 | A01 (FS, +6) | 11 | **new** |
| **A26** | **V-201 dehydration upgrade: vendor design and delivery (24 weeks)** | 8 | 24 | 32 | A01 (FS, +4) | 18 | **new** |
| **A27** | **CO2 dense-phase relief device: vendor qualification and delivery (20 weeks)** | 10 | 20 | 30 | A01 (FS, +6) | 20 | **new** |
| **A28** | **H2 detection and UV/IR package: design, procurement, FAT (14 weeks)** | 10 | 14 | 24 | A01 (FS, +6) | 20 | **new** |
| **A29** | **PSA fatigue assessment (VIII-2 Pt 5 / B31.12 cyclic, 8 weeks)** | 8 | 8 | 16 | A01 (FS, +4) | 37¹ | **new** |
| **A30** | **CFD dispersion study (buoyancy-aware) and detector siting (10 weeks)** | 6 | 10 | 16 | A01 (FS, +2); gated into A06 by a finish-to-finish link | 8 | **new** |
| **A31** | **Flare package erection, relief and detection commissioning** | 34 | 8 | 42 | A25 (FS, 0) | 11 | **new** |

¹ A29's 37 weeks is float to handover, not the governing constraint. The fatigue assessment is a
**fabrication-release hold** on the PSA package at wk 16: the PO is placed at wk 2–6 on the
vendor's standard bed, and the vendor may not release bed fabrication until the assessment closes.
If it requires a bed change, the PSA package takes a 4-week slip and A11 loses its float behind
A22 — that is the largest single schedule risk this rebuild creates.

## Milestones

| wk | milestone | acceptance | rev A |
|---|---|---|---|
| 4 | design freeze | P&IDs issued Rev 1; all datasheets released | 4 |
| 8 | all long-lead POs placed **including the convection-bank and E-103 scope** | vendor acknowledgements, lead times and the convection-bank scope confirmed in writing | 6 |
| 16 | HAZOP close-out | 59 rows dispositioned; 12 basis-invalidating actions either closed or re-issued into the basis; SIL targets assigned | 12 |
| 24 | detailed engineering complete | AFC drawings; MTO frozen with the 8 new packages in it | 20 |
| 30–38 | convection bank, boiler, V-306, V-201, flare and E-103 on site | delivery inspections; the convection bank (wk 34) is the gating delivery and E-103 (wk 38) the last | 32 |
| 32 | foundations complete | civil completion certificate | 28 |
| 40 | mechanical completion of the reformer train | equipment set, alignment records | 36 |
| 44 | piping mechanical completion | hydrotest and reinstatement complete | 40 |
| 48 | systems complete, inerted, first hydrogen at the battery limit | loop checks, N2 test, drying, catalyst reduction; PSA on spec | 44 |
| 51 | performance test passed | 2.0 t/h at 99.97 mol %, 18.12 t/h CO2 captured, **and the 28.23 t/h LP steam balance demonstrated with the boiler and the convection coil** | 46 |
| 53 | handover | punch list closed; operating procedures issued, including the new detection, flare and dense-phase relief systems | 48 |

## Critical path — 53 weeks

Two chains are zero-float. Both reach handover at wk 53; both must be managed, and neither has
slack to give the other.

1. **Through the reformer's own delivery (new):**
   A01 (0–4) → A02 (2–8) → **A22 (8–34)** → A11 (30–40) → A12 (34–44) → A18 (45–48) →
   A19 (48–51) → A20 (51–53).
2. **Through detailed engineering (was the whole rev-A path):**
   A01 → A06 (4–24) → A10 (20–32) → A11 → A12 → A18 → A19 → A20.

The rev-A path was A01 → A06 → A10 → A11 → A12 → A18 → A19 → A20 at 48 weeks. The **convection
bank on the reformer package is the new driving item**: it moves the reformer delivery from wk 30
to wk 34 and, with the 20-week detailed engineering and the 3-week performance test, that is the
whole of the 5-week extension. A21 (E-103, delivery wk 38) has **2 weeks of float** and is the
next item to become critical if the exchanger slip is more than a fortnight.

Float on the new scope, as computed: A21 2 · A24 8 · A30 8 · A25 11 · A31 11 · A23 14 ·
A26 18 · A27 20 · A28 20 · A29 37 weeks; A22 has none. None of these is free money — a delivery
slip inside float still costs the commissioning window it was meant to protect.

## What moved, and why it is not recoverable by compressing engineering

- **A06 16 → 20 weeks.** Eight new packages (E-103, a convection coil, an LP steam coil, a boiler,
  V-306, a flare package, a detection package, a dense-phase device) plus a re-issued V-201 add
  P&IDs, datasheets, stress cases and a relief register re-issue. Four weeks is the engineering
  estimate, not a buffer.
- **A07 4 → 8 weeks.** The HAZOP leaves 12 basis-invalidating actions and 14 "calculation
  required" rows; dispositioning them is engineering work, not a meeting.
- **A19 2 → 3 weeks.** The performance test now has to demonstrate the LP steam balance (boiler +
  convection coil), the detection coverage and the flare back-pressure, not only 2.0 t/h and 90 %.
- **A02 4 → 6 weeks and a 26-week lead.** The convection bank is a reformer-vendor scope change
  inside a live PO. It is the one extension that could be bought back: if the vendor can carry the
  convection bank on the existing tube-bundle lead (24 weeks from wk 8 = wk 32, with the bank
  delivered separately), A22 finishes at 32 rather than 34 and the plan returns to ~51 weeks. That
  is a vendor question, not a planner's assumption, and it is _not_ in the 53 weeks.

## What this schedule is not

- **Not resource-loaded.** No manhour histogram, no vendor slot allocation, no winter-working
  allowance (the −15 °C basis case remains a commissioning constraint on A17/A18).
- **Not a re-logic of the frozen plan.** The rev-A overlaps are reproduced, not improved. A
  clean re-logic (A12 and A13 sequenced rather than overlapped, A14 and A18 not overlapped) would
  read longer; this rebuild deliberately keeps the comparison to the frozen plan honest.
- **Not costed against manhours.** The CAPEX delta in `model/field_results.json` is equipment and
  allowance based; the four extra engineering weeks in A06 and A07 are inside the rev-A project
  stack's EPCM line, not added to it. A 4-week EPCM extension at the rev-A rate (32.76 MUSD over
  the plan's engineering window) is roughly 1.5–2 MUSD and is _not_ in the delta — an
  understatement, stated.
- **Not verified by a scheduler.** The network, lags and float are computed by
  `model/field_cost.py`; a planner's own P6 model should reproduce the 48-week baseline before it
  is trusted with the 53.

## Verification record

| # | Check | Result |
|---|---|---|
| V1 | the same lags and link kinds on the frozen 20-activity set reproduce rev A | **48 weeks**, and the rev-A critical path A01-A06-A10-A11-A12-A18-A19-A20 is inside the zero-float set (the overlapping lags also make A13, A14, A15 and A17 zero-float) — asserted in `field_cost.py`, it raises if the rebuild drifts |
| V2 | the new duration | 53 weeks = A20 finish; +5 weeks on 48 |
| V3 | every new delivery has a commissioning constraint | A21→A12, A22→A11, A23→A17, A24→A11, A25→A31, A26→A15, A27→A15, A28→A17, A30→A06; A29 is a hold point, not a link |
| V4 | float accounting | the eleven new activities carry 2–37 weeks of float; only A22 is on the zero-float set |
| V5 | A22 is the only new item on the critical path | it delivers the convection bank; its 6-week extension is the whole of the delta |
