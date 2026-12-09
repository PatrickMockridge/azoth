# AZ-FEED-09 — design changes from the independent HAZOP, safety group

Rev B · 9 December 2026 · companion to `hazop/safety_case.md` (Rev B) and
`model/relief_results.json` / `model/consequence_results.json`.
Every recomputed number carries the azoth id that produced it; every id is
`partially_verified` and no number here is a design deliverable.
`RANGE_CHECK_SKIPPED` on a sizing row means "never checked", not "passed".

## 1. The changes, with dispositions

| HAZ id | Change made | Recomputed number (calc_id) | Disposition | Why |
|---|---|---|---|---|
| **HAZ-54** | V-302 gets a **knockout drum V-306** (D 1.81 × 3.62 m T/T) ahead of the PSV, and the PSV is sized on the **vapour only**. Omega route rejected. | 6.681 kg/s two-phase → 74.73 mol% vapour over water (`eos.pt_flash`); drum D 1.81 × 3.62 m, 398.09 / 134.61 mol/s (`process.separator`); vapour 4.256 kg/s, Z 0.9936, κ 1.3971 (`process.blocked_outlet_relief`); **K orifice**, 1.2989 in² req. / 1.838 sel. (`process.psv_sizing`) | **Closed** | The flash shows a liquid phase to remove and a vapour with gas properties, so the API 520 gas branch is valid and returns a ladder letter. The omega branch has no mixture property id, selects no orifice, and 36 % of the mass is water the flare cannot take. |
| **HAZ-55** | LP header sized for the **new simultaneous load**; flare duty, tip and API 537 radiation produced for the first time. | 4.812 kg/s simultaneous (`process.pipe` at 673.66 mol/s); DN300, **0.400 bar** drop, back pressure **1.60 bara** = 1.7 % of set; **Mach 0.17** (`eos.sound_speed` 710.2 m/s); flare **163.9 MW**, 51.6 m/s tip (`process.flare`); **198.8 W/m² at 100 m**, 843.7 W/m² at 30 m, **sterile radii 0 m** (`process.api537_flare_flame_model`) | **Closed** (engineering numbers); flare-package pricing carried | The package had no flare capacity, back-pressure or radiation result at all. It now has all three, on the load the drum route actually produces. Pricing the flare package is a procurement action outside this group. |
| **HAZ-56** | X-301 specified as **rupture disc (122.1 bara) + restriction orifice, or vendor-qualified dense-phase PSV**, vented to a dedicated cold vent and **not to the LP flare**; **tag register fixed** — V-305 is the 1.7 bara drum, the 50 barg sieve becomes **V-307**. | 840.3 kg/m³, Z 0.307 at 134.2 bara (`eos.co2_srk_density`); κ 14.30, Z 0.254 (`process.check_valve_leak_relief`); gas branch 0.001255 in² / 9.19 kg/s, liquid branch 0.001675 in² / 6.89 kg/s, both "D" (`process.overpressure_protection_study`); triple point 5.18 bar / 216.6 K (`eos.co2_phase`) | **Carried** (device specified, sizing is vendor) | Both API 520 branches answer the smallest ladder orifice with 65–88× the leak's capacity, which is the proof that no branch belongs at this state; dry ice below 5.18 bar rules out the flare route. The tag conflict is resolved in the register. |
| **HAZ-57** | V-304 re-checked against **fire and the 0.117 kg/s leak**; fire case governs; **E orifice withdrawn, G (0.503 in²)** selected. | Fire heat input 765.3 kW over 33.3 m² (`process.fire_case_relief`); fire 1.0546 kg/s → 0.3274 in² → **G** (`process.psv_fire_sizing`); study: fire governs, F 0.307 in² at 0.2999 req., capacity 1.0795 kg/s (`process.overpressure_protection_study`); **E capacity 0.6265 kg/s** (`process.psv_sizing`) | **Closed** | The E covers both process cases (0.5556 and 0.117 kg/s) and fails on the fire (1.0546 kg/s). F would leave 2 % margin, so the fire-specific screen's G is selected. |
| **HAZ-58** | H2 **detection and layout philosophy** written: UV/IR flame detection, H2 high-point point detection, CO2 low-point detection, ventilation and IEC 60079 classification, exclusion zones bounded by the screening contours with the CFD caveat and scope. | 0.117 kg/s → **31.9 m** to LFL (`process.gas_dispersion`); 25 mm bracket 1.811 kg/s → **139.0 m** to LFL, 7 993 m³ cloud (`process.check_valve_leak_relief`, `process.gas_dispersion`); 5.40 m to 4.73 kW/m² (package `process.jet_fire`) | **Carried** (philosophy issued; CFD and detector layout are FEED deliverables) | The Gaussian plume cannot represent a buoyant, detonable H2 cloud and radiation is not the design parameter for an invisible flame. Detection is the protection and CFD is the layout route; no azoth model covers detonation or ignition probability. |
| **HAZ-40** | PSA fatigue made an **explicit vendor deliverable** (ASME VIII-2 Part 5 + B31.12 cyclic assessment) and the cycle basis put in the bed/valve datasheet. | 262 800 cycles/y per bed, 5.256 × 10⁶ over 20 years at 35 barg design (carried from `core_h2_results` fatigue; no azoth fatigue id) | **Carried** (vendor data) | There is no fatigue model in azoth and none is claimed. The earlier "9 000 cycles/y" basis is arithmetically impossible on a 2 min cycle. |

## 2. The two changes that move a number the rest of the package depends on

**The governing relief case changes size, not identity.**  V-302 is still the governing case,
but the train now relieves **4.812 kg/s** to the header instead of **7.237 kg/s** — a 34 %
reduction, because 2.425 kg/s of water goes to the drum sump instead of the flare.  Every
header, flare and radiation number in the package must be read against 4.812 kg/s from now
on.  The 7.237 kg/s figure in `relief_results.json` Rev A and in the HAZOP worksheet is
superseded.

**V-304's device changes from E to G.**  Any datasheet, spare-part list, tailpipe size or
flare-branch connection written for an E orifice on the H2 product buffer is wrong.  The G
orifice is 2.6× the area and passes 1.5× the flow; the tailpipe and the header branch must be
checked against it.

## 3. What the numbers rest on, and where that could break

| Change | Rests on | Broken by |
|---|---|---|
| V-306 drum and K orifice | the flash splitting 74.7/25.3 mol% at 37.41 bara / 313.15 K | a different relieving pressure or an absorber sump temperature that keeps the water in the vapour |
| V-304 G orifice | 33.3 m² exposed shell on a 10 m³ buffer | freezing the buffer geometry at ≤ 16.7 m², where the E would hold |
| Header DN300 / 1.60 bara | 186 m equivalent at 4.812 kg/s, flare base 1.20 bara | a longer route, more bends, or a lower flare base pressure |
| Flare 163.9 MW | 4.7745 kg/s of priceable gas at the class's radiative fraction 0.18 | a lower radiant fraction (H2 radiates less) lowers the duty; a CO row in ISO 6976 would raise it 0.8 % |
| X-301 device | vendor qualification of dense-phase hardware | any vendor that will not warrant a dense-phase PSV, which forces the rupture disc + RO route |

## 4. Register of what stays open

1. **V-304 buffer geometry** — 33.3 m² is an ASSUMPTION and it decides F versus G.  Freeze it
   before the datasheet.
2. **V-306 mechanical design** — wall thickness, weights and nozzle loads; `auto_size` does not
   run it, and its `vessel_volume` field (2 m³) disagrees with its own D and L (9.29 m³).
3. **Header Mach** — 0.17 is arithmetic on `eos.sound_speed` and an ideal-gas density at
   2 bara.  `process.real_gas_fanno_release` refused `upstream_z` three times (1, 1.0, 1) and
   could not be used; the margin to the 0.5 criterion is a factor of three, so the assumption
   cannot change the verdict, but the id should be fixed and the call re-run.
4. **Flare stack height and tip count** — the point source returns zero sterile radii at
   163.9 MW with a 30 m stack.  A multi-point or CFD assessment and a stack-height decision
   are FEED deliverables; the zero must not be read as a zero plot boundary.
5. **`process.flare` has no ISO 6976 row for CO** — a syngas flare duty cannot be priced with
   CO in the stream; the duty here is 0.8 % low on that account.
6. **`process.relief_disposal_network`** is scripted in `model/safety_relief.py` but was not run
   in this tranche; the 4.812 kg/s simultaneous total is arithmetic on the V-302 vapour and
   V-304 rows.
7. **X-301 vendor sizing and the dry-ice/cold-temperature assessment** — this package
   specifies the device, it does not size it.
8. **CFD dispersion and detector placement** — no azoth id covers detonation, confined
   explosion, ignition probability, embrittlement or permeation; those are study and vendor
   deliverables.

## 5. Provenance of this tranche

- Calculations: 24 `azoth_calc` calls, all `partially_verified`; the ids used are
  `eos.pt_flash`, `eos.co2_srk_density`, `eos.co2_phase`, `eos.gerg2008_h2_phase`,
  `eos.sound_speed`, `process.blocked_outlet_relief`, `process.separator`,
  `process.psv_sizing`, `process.psv_fire_sizing`, `process.fire_case_relief`,
  `process.overpressure_protection_study`, `process.pipe`, `process.flare`,
  `process.api537_flare_flame_model`, `process.check_valve_leak_relief`,
  `process.gas_dispersion`.
- Plan record: azoth_plan **D1** (route A, the knockout drum, chosen over route B, the omega
  method) and **D2** (candidate C: the ports' declared `RANGE_CHECK_SKIPPED` carried as
  warnings beside every number).  The recalculation that closes HAZ-54 is D1 candidate A;
  the trip that reopened D1 three times was the header Mach call, not the route.
- Interpreter runs were refused in this session, so `model/safety_relief.py` and
  `model/safety_consequence.py` are committed unexecuted; the JSON beside them was written
  from the same calls made through `azoth_calc`.
