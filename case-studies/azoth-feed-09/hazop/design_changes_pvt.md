# AZ-FEED-09 Rev B — PVT/subsurface design changes for HAZ-43, HAZ-44 and HAZ-47

Rev B · 9 December 2026 · 100 MW SMR + CCS blue hydrogen FEED · St Fergus / Peterhead
Owner: PVT/subsurface · Status: screening/FEED, not for construction

This note closes the PVT/subsurface actions of the independent HAZOP
([worksheet.json](worksheet.json), [report.md](report.md) §6 F7 and §7 actions 11–12) in the
CO₂ export and storage scope. It is the companion to
[model/pvt_results.json](../model/pvt_results.json) (Rev B) and
[model/pvt_co2_export.py](../model/pvt_co2_export.py). Every recomputed number below is either an
azoth result with its `calc_id` or arithmetic on one; where azoth has no model the row says so.
The only new azoth call in this revision is `eos.eos_cg_phase` (C18); the rest of the evidence is
the recorded Rev A evidence, re-used with its original `calc_id`, verification and warnings.

**Mapping note.** The fix brief names HAZ-44 as the hydrate/corrosion item and HAZ-47 as the
non-condensable item. The frozen worksheet names HAZ-44 as *non-condensables above 0.5 mol%* and
HAZ-47 as *store injectivity / 100 m depth*. The table below is keyed to the worksheet id (so the
HAZOP close-out table and this note agree) and names the brief's topic in the second column. All
four topics the brief asks for are delivered.

## Basis conditions written in this revision

These are now basis conditions, not assumptions buried in the text. They are carried in
`model/pvt_results.json` under `basis_conditions`, and they must be propagated to
`model/feed09_basis.json` (A07, A23, A24) and to the report's CO₂ section by the planner.

| Basis condition | Rev A | Rev B | Evidence |
|---|---|---|---|
| Store depth (reservoir top, TVD below sea surface) | 100 m (the only depth in the brief) | **≥ 1000 m** | 100 m fails: BHP 19.546 bara vs fracture 16.603 bara (−2.944 bar); 1000 m passes: 102.600 vs 152.349 bara (+49.749 bar) — C14/C15, radial Darcy hand screen (no azoth injectivity id) |
| Dehydration guarantee | < 50 ppmv H₂O | **< 30 ppmv H₂O** | 30 ppmv is 143.2× below the 4296.6 ppmv solubility bound at 111 bara / 20 C — C10/C20 |
| Non-condensables | < 0.5 mol% | **< 0.5 mol% (held, exactly at limit)** | 59.464 bar bubble point, 51.536 bar margin at 111 bara — C8/C22 |
| CO₂ density for the volumetric flow | 806.4 kg/m³ (SRK only) | **806–922 kg/m³ band** | SRK 806.364 (C2); reference band 922 (A20); 22.47–19.66 m³/h at 18.124 t/h — C19 |

## Design-change table

| HAZ id (worksheet) | Brief topic | Change made | Recomputed number with calc_id | Disposition | Why |
|---|---|---|---|---|---|
| **HAZ-43** | Water breakthrough past V-201; hydrate and carbonic-acid corrosion (brief HAZ-43 and HAZ-44) | Dehydration guarantee tightened 50 → **30 ppmv mol** and written as a basis condition. V-201 re-sized from 2 × 0.8 m³ at 20 wt% to **2 × 1.4 m³ at 12 wt% design loading** (8 h cycle, 13.64 kg/h water). TDLAS water analyser after V-201: alarm 15 ppmv, **trip 25 ppmv** to vent and trip K-204. Barrier stated: carbon steel + **3 mm CA** for dry CO₂, **316L** for wet CO₂ / E-102 / E-201…E-204, **−29 °C** minimum metal temperature. Corrosion monitoring: UT/coupons at line low points and the first 10 km, iron count in knock-out, periodic Karl Fischer cross-check. | 30 ppmv = **143.2×** below the 4296.6 ppmv solubility bound at 111 bara / 20 C — `eos.component_solubility_in_co2_ppm` (C10, C20), partially_verified, acid-carrier warning. Hydrate temperature at 111 bara = **12.5 °C**, seabed 5 °C → **7.5 °C subcooling** — C11/C21, literature bound, **no calc_id** (F1: three hydrate solves refused on the dry stream). Sieve: 109.1 kg water/cycle, **1.399 m³/bed at 12 wt%** (2.798 m³ for 2 beds); existing 2 × 0.8 m³ gives 4.57 h at 12 wt% or 7.63 h at 20 wt% — C24, hand screen. Material/CA: 3 mm CA, 316L wet, −29 °C — report §5, C25/C12, qualitative. | **Closed** | The 30 ppmv specification meets the 30 ppmv store limit and leaves the water 143× below the solubility bound, so there is no free water for hydrate or carbonic acid. The sieve upgrade and the analyser/trip turn the guarantee into a barrier. The vendor guarantee and the instrument are procurement conditions, not open calculations. |
| **HAZ-44** | Non-condensables above 0.5 mol% (brief HAZ-47) | 0.5 mol% specification held. On-line **GC-TCD** analyser at the K-204 discharge: 0–5 mol%, repeatability ±0.02 mol%, alarm 0.3 mol%, **trip 0.5 mol%** (close export SDV, vent CO₂, trip K-204). **Vent/purge at the V-305 suction drum.** Bubble/dew margin stated at 111 bara / 20 C. | 0.5 % N₂/CH₄/H₂ blend: bubble **59.464 bar**, dew **57.905 bar** at 20 C; at 111 bara bubble margin **51.536 bar**, dew margin **53.095 bar**; two-phase width **1.559 bar**; governing mid-line margin **50.373 bar** — `eos.bubble_pressure` + `eos.dew_pressure` (C8, C13, C22), partially_verified. Linear screening at 2 %: ~65.944 bar bubble, ~45.1 bar margin (not an azoth result). | **Carried** | The 0.5 % design case is closed and the analyser/trip is specified: the dense phase is not at risk (51.5 bar margin), so the 0.5 % specification and the analyser trip are the control, not the hydraulic margin. The 1 %/2 % azoth sensitivity requested by the HAZOP action is a linear screening only; carry the 1 %/2 % calculation to the next verification pass. |
| **HAZ-47** | Export route needs a bottomhole pressure the store cannot take (store depth) | Store depth made a **basis condition at ≥ 1000 m TVD**; the 100 m case rejected. Minimum-depth screen added: fracture-only threshold **150.3 m**, dense-phase threshold **723.9 m** (p_res = 73.8 bara, the CO₂ critical pressure). 1000 m basis case: BHP 102.600 bara vs fracture 152.349 bara. | 100 m: **19.546 bara** BHP vs **16.603 bara** fracture, margin **−2.944 bar** — C14, radial Darcy hand screen, no calc_id; rho/mu from `eos.co2_srk_density` + `eos.co2_viscosity`. 1000 m: **102.600 vs 152.349 bara**, margin **+49.749 bar** — C15. Minimum dense-phase depth **723.9 m** (BHP ~77.12 vs fracture ~110.70 bara, +33.6 bar) — C23. | **Closed** | The 1 km basis passes with +49.7 bar; the 100 m case fails by 2.9 bar. The depth is now a basis condition in `model/pvt_results.json`; the store siting, core and fracture-gradient data remain a pre-FEED action, but they no longer leave the basis depth as an assumption. |
| Cross-cutting | Volumetric flow quoting | CO₂ density band **806–922 kg/m³** quoted wherever the volumetric flow is quoted: line hydraulics, purity section and basis conditions. | 806.364 kg/m³ (C2) to 922 kg/m³ reference band (A20); **22.471 / 19.653 m³/h** at 18.124 t/h; velocity **0.1925 / 0.1684 m/s**; dp **2.326 / 2.034 bar** — C19, `eos.co2_srk_density` + `eos.eos_cg_phase` + arithmetic. | **Closed** | No volumetric flow is now quoted at a single density: the 8 in line does not hide a 14 % density uncertainty. |

## Water-spec decision

**Decision: adopt 30 ppmv mol H₂O as the export basis condition, with a 2 × 1.4 m³ mol-sieve
upgrade at 12 wt% design loading and a TDLAS analyser/trip at 25 ppmv.**

- The Rev A basis (50 ppmv) fails the 30 ppmv store limit (C16, A13). The Rev B basis meets it.
- The margin to the solubility bound is the reason the barrier works: 30 ppmv is 143.2× below the
  4296.6 ppmv bound at 111 bara / 20 C (C10, C20). At 50 ppmv the margin was 85.9× — still below
  the bound, but the store limit was failed and the margin was thinner.
- The hydrate barrier is the guarantee, not the line temperature: CO₂ hydrate at 111 bara is
  about 12.5 °C (literature bound, C11/C21; **no azoth hydrate result** — three solves refused on
  the dry stream, F1) and the 5 °C seabed is 7.5 °C inside the hydrate region **if free water
  exists**. At 30 ppmv the water is dissolved, so no free water and no hydrate; if water breaks
  through, the analyser trips at 25 ppmv before free water reaches the line.
- The sieve is re-sized because a <30 ppmv guarantee should not use the full 20 wt% equilibrium
  capacity: 109.1 kg water per 8 h cycle at 12 wt% needs 1.399 m³/bed (2.798 m³ for two beds),
  not 0.839 m³/bed at 20 wt% (C24). Keeping the existing 2 × 0.8 m³ beds would require a 4.57 h
  cycle at 12 wt%, which is not compatible with the 8 h regeneration assumption. The alternatives
  are a third bed (2 of 3 online) so the 4.6 h cycle is covered, or a vendor guarantee at 4.6 h;
  the 2 × 1.4 m³ upgrade is preferred because it keeps the 8 h cycle and the tighter guarantee.
- **Carried:** the vendor's <30 ppmv guarantee (at the stated inlet 1839 ppmv, 13.64 kg/h, 8 h
  cycle), the analyser procurement and its sample-conditioning, and the 30 ppmv limit written into
  the store contract. These are procurement/commercial conditions, not open calculations.

## Store depth

**Basis condition: reservoir top ≥ 1000 m TVD below sea surface.** The 100 m case in the brief is
rejected: at 18.12 t/h the radial Darcy screen needs a bottomhole pressure of 19.546 bara against a
16.603 bara fracture pressure (−2.944 bar) — the formation cannot take the rate without fracturing.
At 1000 m the same rate needs 102.600 bara against 152.349 bara (+49.749 bar). The minimum depth
that passes as a *dense-phase* store is 723.9 m (reservoir pressure reaches the 73.8 bara CO₂
critical pressure); the fracture criterion alone passes at about 150 m, but that is a gas store at
about 16 bara, not a dense-phase store. 1000 m is the basis case with a demonstrated margin. The
permeability (100 mD), thickness (50 m), drainage radius (500 m) and fracture gradient
(1.5 × hydrostatic) remain assumptions; siting and core data are a carried pre-FEED action.

## Hydrate/corrosion barrier (HAZ-44 in the brief)

- **Barrier:** the 30 ppmv dehydration guarantee plus the TDLAS water analyser trip. No free water
  means no hydrate and no carbonic acid. The line temperature (5 °C seabed, 7.5 °C subcooling to
  the 12.5 °C hydrate point) is not a barrier on its own.
- **Material and corrosion allowance:** carbon steel with **3 mm CA** for dry CO₂; **316L** for wet
  CO₂, the E-102 process-gas cooler and E-201…E-204; **−29 °C** minimum metal temperature on the
  CO₂ line. These are the report §5 selections and are unchanged.
- **Alarm/analysis basis:** TDLAS water analyser after V-201 (0–100 ppmv, alarm 15 ppmv, trip
  25 ppmv to vent and trip K-204); on-line GC-TCD non-condensable analyser at the K-204 discharge
  (0–5 mol%, alarm 0.3 mol%, trip 0.5 mol%); UT/coupons at the line low points and the first 10 km,
  iron count in knock-out, periodic Karl Fischer cross-check. No azoth corrosion-rate model exists;
  the 3 mm CA is a materials allowance, not a calculated rate.

## Non-condensables (HAZ-47 in the brief)

The 0.5 mol% specification is held because it sits exactly at the limit. At 111 bara / 20 C the
0.5 % N₂/CH₄/H₂ blend has a bubble point of 59.464 bar and a dew point of 57.905 bar (C8, C13);
the dense-phase margin is 51.536 bar to bubble and 53.095 bar to dew at the battery limit, and
50.373 bar at mid-line (C9, C22). The dense phase is therefore not the risk at 0.5 % — the
specification is. The GC-TCD analyser alarms at 0.3 mol% and trips at 0.5 mol% (close the export
SDV, vent the CO₂, trip K-204), with a vent/purge at the V-305 suction drum. A linear screening
puts the 2 % bubble point at about 65.944 bar and the margin at about 45.1 bar; the 1 %/2 % azoth
calculation is carried to the next verification pass.

## Evidence, verification and limits

| Claim | Value | Unit | Calc id | Verification | Warning |
|---|---|---|---|---|---|
| Water solubility bound | 4296.6 | ppmv mol | `eos.component_solubility_in_co2_ppm` (C10) | partially_verified | screening bound from a 99.99 % water / 0.01 % nitric-acid carrier; no pure-water id |
| Water margin at 30 ppmv | 143.2 | × | C20 (arithmetic on C10) | partially_verified (solubility); arithmetic hand-screen | 5 °C solubility is lower and not calculated |
| Hydrate temperature at 111 bara | 12.5 (12–13) | °C | none (C11, C21) | hand_screen_no_calc_id | three azoth hydrate solves refused on the dry stream (F1) |
| Bubble point, 0.5 % blend at 20 C | 59.464 | bar | `eos.bubble_pressure` (C8) | partially_verified | PR cubic; 0.5 % split is an assumption |
| Dew point, 0.5 % blend at 20 C | 57.905 | bar | `eos.dew_pressure` (C13) | partially_verified | PR cubic |
| Bubble/dew margin at 111 bara | 51.536 / 53.095 | bar | C22 (arithmetic) | partially_verified (bubble/dew); arithmetic hand-screen | 1 %/2 % values are a linear screening |
| 100 m BHP vs fracture | 19.546 / 16.603 | bara | C14 | hand_screen_no_calc_id | no azoth injectivity id; rock properties assumed |
| 1000 m BHP vs fracture | 102.600 / 152.349 | bara | C15 | hand_screen_no_calc_id | not a sited reservoir |
| Minimum dense-phase store depth | 723.9 | m TVD | C23 | hand_screen_no_calc_id | interpolated between the 100 m and 1000 m rho/mu screens |
| Mol-sieve bed at 12 wt% | 1.399 | m³/bed | C24 | hand_screen_no_calc_id | no azoth mol-sieve id; 12 wt% and 650 kg/m³ assumed |
| Density band | 806.364–922 | kg/m³ | C2, C18, C19 | partially_verified | 922 is the brief's reference band; azoth reference Z 0.2306 gives 869.0 kg/m³ |
| CO₂ reference Z (EOS-CG) | 0.230638 | – | `eos.eos_cg_phase` (C18) | partially_verified | pure CO₂ only |

**Carried after this revision:** the vendor <30 ppmv guarantee and the analyser procurement; the
1 %/2 % azoth non-condensable calculation; the store siting, core and fracture-gradient data; a
5 °C water-solubility check (the 4296.6 ppmv bound is at 20 °C, and the 5 °C wellhead solubility is
lower); and the 922 kg/m³ band end, which is the brief's conservative reference band rather than an
azoth output. None of these reopens the two basis decisions — 30 ppmv and ≥ 1000 m — which are
established by the numbers above.
