# AZ-FEED-09 — independent HAZOP report

Rev B · 9 December 2026 · 2.0 t/h H2 at 90 % capture on 111.30 MW total NG · St Fergus / Peterhead
Prepared by the independent HAZOP team for the frozen basis in `hazop/basis.md`.
Companion deliverable: [`worksheet.json`](worksheet.json) — 59 rows, one per meaningful node × guideword deviation.

**Headline.** 59 rows over the 10 frozen nodes, 38 rated high before action and 21 medium.
**12 actions invalidate one of the five frozen claims** (90 % capture, 2.0 t/h H₂, 70 barg H₂, 110 barg CO₂,
the relief case). The two that matter most are the energy closure — the plant is about 9 MW short unless the
reformer feed/effluent and convection preheat are realised — and the governing relief case, which has a load
and no device. Neither is a new discovery: both are stated in the design report. What this HAZOP adds is that
they are not isolated items. Each of them propagates into the other four claims, and the package does not yet
contain the calculation that closes either.

---

## 1. Purpose and independence

The design team issued the package for independent HAZOP. This review works only from the frozen basis
(`hazop/basis.md`), the issued report (`report/AZ-FEED-09-Report.md`), the model results (`model/*_results.json`)
and the package's own traceability register (`data/TRACEABILITY.md`). No design file, basis file or model file
was edited. No design-team member contributed to a row, a severity or an action.

Every consequence number in the worksheet is taken from the package with its `calc_id` or the arithmetic it
rests on, and is repeated in the row's `numbers` array with its source file. Where the package has no number,
the row carries an action to calculate it rather than a plausible figure. **No new azoth calculation was run for
this HAZOP**: the review could be completed from the package, and where the package is silent the row asks for
the calculation instead of supplying a number.

## 2. Method and team

The four-role pipeline of `agents/hazop/README.md` was run: chair, process engineer, safety engineer, scribe.
The roles ran in sequence in one independent session (this session had no subagent-spawn tool), so the row
field `role` records which engineering pass evaluated each row — `process` or `safety` — and the chair is
accountable for the worksheet and this report. The chair carried no method of its own; the scribe rendered the
worksheet and this report.

IEC 61882 guidewords were applied node by node on the frozen 10-node list. A guideword that has no meaning at a
node was not forced into a row: the skips are listed with their reasons in §4. Where the same physical event is
reachable from two nodes (for example the blocked absorber outlet from node 5 and the missing V-302 orifice from
node 10), it appears once as a process deviation and once as a relief/device deviation, and the cross-reference
is explicit.

**Risk matrix.** Severity S1–S4 against likelihood L1–L4, rated before action:

| | L1 rare | L2 unlikely | L3 possible | L4 likely |
|---|---|---|---|---|
| **S1** minor | low | low | low | medium |
| **S2** moderate | low | low | medium | high |
| **S3** major | low | medium | high | high |
| **S4** catastrophic | medium | high | high | high |

S4 covers a fatality, a fire or explosion, loss of containment of the asphyxiant CO₂ inventory or plant loss.
L3 is used for the credible single failures this basis actually creates (an exhausted ZnO guard, a flame-out, a
solvent circulation loss). The high count is dominated by the open relief case and the conditional energy basis;
it is a pre-action rating and most rows fall once their actions close.

## 3. Evidence base and screening labels

| Evidence | Used for | Status as the package states it |
|---|---|---|
| `model/relief_results.json` | all relief loads, PSV areas, the header sum | every row `partially_verified` screening; `process.psv_sizing` carries 10 `RANGE_CHECK_SKIPPED` per call and `process.fire_case_relief` 3 |
| `model/consequence_results.json` | H₂ release, dispersion, jet fire, CO₂ dense state | **SCREENING** for `process.gas_dispersion` and `process.jet_fire`; the CO₂ states are `eos.co2_srk_density` / `eos.co2_phase` |
| `model/hmb_results.json` | reformer, shift, capture split, flue, reboiler duty, energy closure | derived and `process.gibbs_reactor` / `eos.pt_flash`; `executed: false` — the calls were made individually through the harness |
| `model/equipment_results.json` | equipment sizes, CO₂ train, energy verdict | azoth ids where they exist; V-101/V-102/T-101/T-103 are hand basis (Souders-Brown, 1.2 / 2.5 m/s), not azoth results |
| `model/pvt_results.json` | CO₂ dense phase, line hydraulics, injectivity, purity | `darcy_weisbach` is `source_needed`; injectivity, hydrate, purity and dry ice have **no calc_id** (`hand_screen_no_calc_id`) |
| `model/core_h2_results.json` | H₂ state, compression, line, inventory, cycling | `eos.gerg2008_*` / `eos.leachman_*`; fatigue and Joule-Thomson are ASSUMPTION with no id |
| `model/field_results.json` | flare-package absence, cost context | hand basis / class 4 |

Two statements must travel with every number taken from this package:

- **The H₂ dispersion and jet-fire numbers are SCREENING.** The 31.9 m LFL contour, the 46.8 m half-LFL contour
  and the 5.40 m distance to 4.73 kW/m² are not layout distances and are not detector-placement distances. The
  Gaussian model has no buoyant-rise term, the plume is 14 times lighter than air, and an H₂ flame is nearly
  invisible so radiation is not the design parameter.
- **Every relief number is a screening value with its range checks never run.** A `RANGE_CHECK_SKIPPED` warning
  says "never checked", not "fine" — it is not a pass.

## 4. Node coverage and guidewords skipped

59 rows over the 10 frozen nodes. Guidewords are given as used / skipped, with the reason a skip has no
meaning at that node.

| Node | Rows | Guidewords used | Skipped, and why |
|---|---|---|---|
| 1. NG reception, metering, desulphurisation | 6 | NO, MORE pressure, LESS pressure, MORE flow, AS WELL AS ×2 | MORE temperature — the NG is at ambient and the basis freezes no process heating here. MORE/LESS level — V-101 level is a knock-out duty, carried in the water/hydrate row (HAZ-06). REVERSE — a backflow into the NG header is a check-valve detail inside the no-flow case (HAZ-01); at 25 bara the reformer cannot reverse into a 40 barg header. PART OF — metering redundancy is an E&I detail in this basis, not a process deviation. OTHER THAN — start-up and purge belong to node 3 (HAZ-15). |
| 2. SMR feed preheat, steam mixing, reformer | 7 | LESS flow (S/C), NO (steam), MORE temperature, MORE pressure, LESS flow (turndown), AS WELL AS, OTHER THAN | MORE flow — the NG over-rate that sets S/C is node 1 (HAZ-04). MORE/LESS level — E-101 drum level is node 9 (HAZ-48). REVERSE — a 25 bara mixer cannot reverse into the 40 barg NG header. PART OF — one tube or pass blocked is not detectable and not a basis case; it is covered by the tube-temperature and turndown rows (HAZ-09, HAZ-11). |
| 3. SMR fuel gas, burners, flue duct, stack | 5 | MORE flow (fuel), LESS flow (fuel), LESS flow (air/ID fan), MORE temperature, AS WELL AS (tail-gas composition) | MORE pressure — firebox pressure is the ID-fan case (HAZ-16). MORE/LESS level — no level in this node. REVERSE — flue reverse flow is the ID-fan/stack-damper case. PART OF — one burner out of service is a burner-management detail inside HAZ-15. OTHER THAN — purge and relight are HAZ-15. |
| 4. HTS/LTS WGS, cooling, condensate | 5 | MORE temperature, LESS temperature, MORE level, LESS level, PART OF (bed bypass) | MORE flow — gas rate is set upstream (HAZ-04). MORE pressure — covered at node 2 (HAZ-10) with V-301 downstream. REVERSE — not credible through two fixed beds. AS WELL AS — wet-CO₂ corrosion is recorded as a materials finding in §8, not forced into a deviation. OTHER THAN — catalyst reduction/regeneration is a vendor procedure, an action under HAZ-20. |
| 5. Amine capture — shifted syngas | 6 | LESS flow, MORE flow, MORE temperature, MORE pressure, AS WELL AS, REVERSE | NO — total gas loss is a node 1/2 trip. MORE/LESS level — absorber/sump level is a carryover variant inside HAZ-28. PART OF — one of two 100 % pumps out of service is not a deviation (it is the normal spare); the loss of both is HAZ-24. OTHER THAN — reclaimer outage is an action under HAZ-28. |
| 6. Amine capture — reformer flue gas | 5 | LESS flow, MORE flow, MORE temperature, AS WELL AS, MORE composition | MORE pressure — the absorber runs at 0.5 barg set by the ID fan; the pressure case is the air-ingress/blower path inside HAZ-31. MORE/LESS level — no level on the flue absorber. REVERSE — flue reverse flow is node 3 (HAZ-16). PART OF — a wash-section loss is a carryover variant of HAZ-30/HAZ-28. OTHER THAN — start-up with the flue bypassing T-103 is a capture-integrity item carried in HAZ-59's cause-and-effect action. |
| 7. PSA, tail-gas recycle, H₂ compression | 6 | MORE pressure, LESS pressure, AS WELL AS, PART OF, MORE pressure (export), OTHER THAN | NO — total H₂ loss is the trip cascade in HAZ-01. MORE/LESS temperature — the PSA feed is at 40 °C and the bed design is 60 °C, so the deviation is bounded by the upstream amine temperature (HAZ-26) and has no independent cause in this basis. REVERSE — export backflow is inside HAZ-39/HAZ-59. |
| 8. CO₂ compression, dehydration, export | 7 | MORE pressure, MORE temperature, AS WELL AS ×2, MORE level, LESS temperature, MORE pressure (store) | LESS flow / NO — low suction trips K-201 through the V-305 level and pressure control (HAZ-45). REVERSE — CO₂ backflow on a trip is a check-valve action carried in HAZ-41. PART OF — one of the two mol-sieve beds in regeneration is the design mode, not a deviation; a stuck regeneration is HAZ-43's cause. OTHER THAN — starting the line below the dense-phase floor is HAZ-46. |
| 9. Steam/BFW, cooling water, utilities | 6 | LESS level, NO (BFW), LESS flow (CW), AS WELL AS ×2, LESS flow (LP steam) | MORE pressure — the E-101 drum over-pressure is carried inside HAZ-48 (the drum has no relief tag at all). MORE/LESS temperature — the cooling-water temperature case is HAZ-50's cause. REVERSE — steam into the BFW line is a check-valve detail. PART OF — BFW pump redundancy is not stated in the basis, so there is nothing to deviate from. OTHER THAN — a cold start is procedure. |
| 10. Relief, flare, blowdown, ESD | 6 | PART OF, MORE flow, AS WELL AS ×2, LESS, OTHER THAN | NO — a PSV failing to open is the demand case inside HAZ-57's action. MORE pressure — overpressure is the cause of every row in this node, not a separate deviation. MORE/LESS temperature — the flare radiation case is inside HAZ-55. REVERSE — header backflow is inside HAZ-59. |

## 5. Risk profile

| Node | Rows | High | Medium | Basis-invalidating |
|---|---|---|---|---|
| 1 | 6 | 2 | 4 | 0 |
| 2 | 7 | 4 | 3 | 1 |
| 3 | 5 | 4 | 1 | 1 |
| 4 | 5 | 2 | 3 | 0 |
| 5 | 6 | 3 | 3 | 0 |
| 6 | 5 | 2 | 3 | 2 |
| 7 | 6 | 5 | 1 | 1 |
| 8 | 7 | 5 | 2 | 2 |
| 9 | 6 | 6 | 0 | 1 |
| 10 | 6 | 5 | 1 | 4 |
| **Total** | **59** | **38** | **21** | **12** |

## 6. The top eight findings

**F1 — The plant is about 9 MW short, and the 90 % / 2.0 t/h combination is conditional on heat integration
that is not designed (HAZ-13).** Gross budget 48.286 MW (25.0 net + 23.286 tail gas, `hmb fuel_balance`);
amine reboilers 16.781 MW and compression 4.37 MW leave 27.14 MW; the cold-feed reformer fired duty is
36.973 MW (`process.heater`). With all consumers the margin is −8.943 MW (`equipment energy_verdict`).
The integration that recovers it — E-103 feed/effluent and the convection section — is **not in the frozen
key-equipment table** (TRACEABILITY I5) and is not modelled. This is the single most important energy finding,
and the basis says so itself; the HAZOP adds that it is also a safety case, because the cheapest ways to close
an 8.9 MW gap are to fire harder (tube life, HAZ-09/HAZ-14) or to take reboiler steam the reformer needs
(HAZ-53).

**F2 — The governing relief case has a load and no device (HAZ-54, HAZ-55).** V-302, blocked absorber outlet,
is 6.681 kg/s (24.05 t/h) **two-phase** at 37.41 bara / 313.15 K (`process.blocked_outlet_relief`), 8.6× the
largest fire case. The port returns a two-phase isentropic exponent of 260 574 where a gas kappa is expected,
so the API 520 gas equation must not be applied — and no omega sizing or knockout drum is in the package, so the
tag has no orifice. The disposal end is equally open: the header sums to 7.2366 kg/s (26 052 kg/h) and the
package contains no flare capacity, back-pressure or radiation result at all (`field_results` excludes the flare
package for want of an azoth kind).

**F3 — The 110 barg CO₂ dense phase cannot be relieved with a conventional device, and the tag register
mixes it up with a 2.5 bara drum (HAZ-56).** At 134.2 bara the fluid is 840.3 kg/m³ and Z 0.307
(`eos.co2_srk_density`); a 0.1 % check-valve leak at 122.1 bara reports kappa 14.30 and Z 0.254
(`process.check_valve_leak_relief`) — an ideal-gas sizing would be wrong by a factor of 11 in kappa and 4 in Z.
Below the triple point (5.18 bar / 216.6 K) any discharge to atmosphere deposits dry ice in the tailpipe and
the flare tip. X-301 is stated not to be sized in this package, and `basis.md` assigns the relief tag V-305 to
both the 50 barg mol sieve V-201 and the 1.7–1.9 bara suction drum — so the register itself must be fixed
before the device can be specified.

**F4 — The flue-gas amine is a 75.7 %-removal machine on a stream 64 % larger than the carbon allocation
implies, and its duty is quoted at the optimistic end of the vendor range (HAZ-18, HAZ-30, HAZ-34).** The
methane slip carries 3.24 t/h of CO₂ into the tail gas, so the flue sees 8.274 t/h (5.035 fuel + 3.239 slip),
not 5.03 t/h; the syngas amine removes essentially all of its 11.863 t/h, so the flue must remove 6.260 t/h —
75.7 % — for the overall 18.123 t/h. The flue reboiler is 6.895 MW at 3.0 GJ/t and the total is 16.781 MW;
at 9.2 kPa dry the specific duty belongs at the top of 2.5–4.0 GJ/t, i.e. up to 22.374 MW. That is a steam
finding, not a solvent finding, and it lands on F1.

**F5 — The LP reboiler steam has no source inside the budget (HAZ-53).** 16.781 MW is 28.23 t/h of 10 bara
steam at 2.14 GJ/t (`hmb amine_duty`). E-101 raises 18.55 t/h of 25 bara steam and that is exactly the S/C 3.0
reaction steam (`equipment utilities.reaction_steam_t_per_h`). The basis' route to close is the flue-gas
convection section, which spends a fired efficiency already assumed at 0.80 — a double count. Either the steam
is not there, or the reformer duty is not met; both take capture below 90 %, and the second is an F1 case.

**F6 — 2.0 t/h is not achieved anywhere in the vendor range, and the H₂ PSV is sized on one scenario
(HAZ-38, HAZ-57).** The modelled product is 1.973 t/h at the 0.90 recovery guarantee (−1.4 % against the basis)
and 1.863 t/h at the vendor's 0.85 low limit. V-304 is an E orifice — the smallest on the API 520 ladder —
sized on the 0.5556 kg/s blocked outlet only; the fire case and the largest credible leak (0.117 kg/s through a
6.35 mm hole at 71 bara) were never checked against it. The 70 barg export claim therefore rests on a device
with one scenario behind it and a product rate 1.4 % below its own basis.

**F7 — The 110 barg CO₂ export specification and its receiving formation are not established (HAZ-43, HAZ-44,
HAZ-47).** The basis specifies 50 ppmv water, which fails a 30 ppmv store limit; free water at a 5 °C seabed is
inside the hydrate region (12.5 °C at 111 bara — a literature bound with no calc_id, because three azoth hydrate
solves refused on a dry stream). Non-condensables sit exactly at the 0.5 % limit, with a 59.464 bar bubble point
and a 50.373 bar margin. And the store itself: at the only depth in the brief (100 m) the required bottomhole
pressure is 19.546 bara against a 16.603 bara fracture pressure — −2.944 bar. The passing case needs a 1 km
reservoir that is not in the basis. A failed injectivity means the captured CO₂ is vented.

**F8 — The hydrogen hazard is an invisible, detonable envelope, and the PSA fatigue duty is 262 800 cycles a
year (HAZ-58, HAZ-40).** A 6.35 mm hole releases 0.117 kg/s (421 kg/h) at 71 bara; the package's own models put
the LFL contour at 31.9 m and 4.73 kW/m² at 5.40 m — **SCREENING**, of the wrong shape for a buoyant plume and
in a dimension that does not govern, because the flame is nearly invisible and the design envelope is the
detonable 18–59 vol% cloud at 0.017 mJ. No detection layout, ventilation basis or UV/IR coverage exists in the
package, and no azoth model covers detonation, embrittlement or permeation. Separately, the 2 min PSA cycle is
262 800 cycles/y per bed (5.256 million over 20 years) at 35 barg with no fatigue assessment in the package —
B31.12 and VIII-2 Part 5 are named as required and not done.

## 7. Actions that invalidate the frozen basis

Twelve rows carry a finding that invalidates one of the five frozen claims. The worksheet tags each with a
`basis_impact` object naming the claim; this is the dedicated register the brief asks for.

| # | Row | Claim invalidated | Finding | Action |
|---|---|---|---|---|
| 1 | HAZ-13 | 90 % capture, 2.0 t/h H₂ | The 48.286 MW budget leaves 27.14 MW for a 36.973 MW fired duty; −8.943 MW with all consumers unless E-103 and convection preheat are realised | Design and calculate the E-103 and convection duty, put 8.9 MW in the H&MB, re-issue the basis only with it |
| 2 | HAZ-18 | 90 % capture | Flue load 8.274 t/h (not 5.03) because of the 3.239 t/h methane slip; 75.7 % removal required on a dilute stream | Calculate the flue load and duty at 0.85 recovery and +10 % slip; write the capture split (A19) into the basis |
| 3 | HAZ-30 | 90 % capture | No flue solvent circulation is calculated and the flue pumps are not in the equipment table; 6.260 t/h must be removed at T-103 | Calculate the circulation and specify a low-flow trip with a stack CO₂ analyser |
| 4 | HAZ-34 | 90 % capture | Flue duty is quoted at 3.0 GJ/t on a 9.2 kPa stream; 22.374 MW at 4.0 GJ/t against a 16.781 MW balance | Re-close the 90 % case at the upper end of the vendor range with the steam in the balance |
| 5 | HAZ-38 | 2.0 t/h H₂ | 1.973 t/h at 0.90 recovery, 1.863 t/h at the vendor's 0.85; no bed-outage case | Obtain the vendor's bed-outage capacity; state whether 2.0 t/h is guaranteed at 9 beds |
| 6 | HAZ-53 | 90 % capture | 28.23 t/h of LP reboiler steam has no source in the equipment list and is not inside the 48.286 MW budget | Add the LP steam source to the equipment table and re-close the energy balance without double-counting the convection section |
| 7 | HAZ-54 | the relief case | The governing V-302 load is two-phase and the tag has no orifice | Choose knockout drum or omega sizing; size and review the device before the safety case is issued |
| 8 | HAZ-55 | the relief case | Header load 7.237 kg/s with no flare capacity, back-pressure or radiation result in the package | Calculate the header hydraulics, tip and radiation contour; price the flare package |
| 9 | HAZ-56 | the relief case, 110 barg CO₂ | The dense phase cannot be sized on the gas equation (kappa 14.30, Z 0.254), dry ice forms below 5.18 bar, and X-301 is unsized; the V-305 tag is ambiguous | Separate X-301 from V-305 in the register and obtain vendor-qualified hardware plus a dry-ice assessment |
| 10 | HAZ-57 | the relief case, 70 barg H₂ | The E orifice is sized on the blocked outlet alone; fire and the 0.117 kg/s leak are unchecked | Calculate both against the E capacity and re-size if either governs |
| 11 | HAZ-43 | 110 barg CO₂ | 50 ppmv water fails a 30 ppmv store spec and free water at a 5 °C seabed is inside the hydrate region (12.5 °C at 111 bara) | Calculate the sieve cycle, add a water analyser trip, negotiate the 30 ppmv specification |
| 12 | HAZ-47 | 110 barg CO₂ | Required BHP 19.546 bara against a 16.603 bara fracture pressure at a 100 m store (−2.944 bar) | Site the store, obtain fracture gradient and injectivity, re-run the screen |

Four claims are invalidated by more than one row: 90 % capture by five (HAZ-13, 18, 30, 34, 53), the relief
case by four (HAZ-54, 55, 56, 57), 110 barg CO₂ by three (HAZ-43, 47, 56) and 2.0 t/h H₂ by two (HAZ-13, 38).
70 barg H₂ is invalidated once (HAZ-57) and is also at risk in HAZ-39 (export overpressure) and HAZ-58
(undetected release).

## 8. Other evidence and consistency findings

The HAZOP reads the package as evidence, so contradictions inside it are findings even when they are not
deviations. These are recorded here rather than as worksheet rows.

1. **Condensate unit error (TRACEABILITY C1).** `hmb_results.json` claims[5] gives the condensate as
   **2.4222 t/h**; the arithmetic in its own note (134.46 mol/s × 18.015 g/mol) is 2 422 g/s = **8.72 t/h**,
   which is what the basis (8 721 kg/h) and the drum sizing (8.82 m³/h) both use. The mole flow is right and the
   unit label is wrong by a factor of 3.6. Fix the label; no balance moves. (Row HAZ-21.)
2. **The energy verdict is contested inside the package.** `equipment_results.json` says the budget is exceeded
   by 5.5 MW before compression and −8.943 MW with all consumers; `hmb_results.json` rev 2 says "the gross
   reading is therefore closed and self-consistent" on an *implied* reformer duty of 27.14 MW, which is not the
   bottom-up fired duty of 36.973 MW. The report takes the 9 MW shortfall. The two rows answer different
   questions and the difference must be stated wherever either number is quoted.
3. **Three values for the CO₂ compression duty**: 1.611 MW (`process.compressor`, four calls, the azoth number),
   1.815 MW (`field_results.compression.train_mw`) and 3.50 MW (vendor, used in `hmb energy_closure`). The
   choice is worth about 1.9 MW on the shortfall — 8.9 MW at the azoth number, 11.3 MW at the vendor bracket —
   and F1 has to carry that range.
4. **Report §1 arithmetic (TRACEABILITY C3).** 48.29 − 16.78 − 2.5 − 1.0 = 28.0 MW, not the 27.1 MW quoted;
   27.1 comes from the 4.37 MW compression basis. Both readings leave the plant about 9 MW short — the
   conclusion survives and the sentence does not. Use one accounting route.
5. **The HAZOP basis stream table has four stale rows (TRACEABILITY §4).** Reformer feed 22 000 kg/h against
   24 050 kg/h; LTS outlet 1 918 kmol/h against 1 847; syngas to amine 1 383 against 1 434; PSA feed 1 224
   against 1 164. None changes a node boundary, a relief load or a duty — but a HAZOP that quotes its own basis
   table would quote the wrong number, so the table is flagged for correction.
6. **Tag register confusion (TRACEABILITY C5, row HAZ-56).** `basis.md` gives V-201 the relief tag V-305 and a
   50 barg design while the note says V-305 is the 1.7–1.9 bara suction drum. One tag cannot be both. The
   relief register must be re-issued before any dense-phase device is specified.
7. **Flowsheet tags do not match the frozen equipment table (TRACEABILITY I4).** `feed09.toml` uses K-101 as the
   PSA feed compressor and K-104 as the H₂ product compressor; the basis and this HAZOP use K-101 for the H₂
   product compressor and K-201…K-204 for the CO₂ train. The node boundaries follow the frozen table; the
   flowsheet must be reconciled before the DEXPI exchange.
8. **K-101 interstage is 45.8 bara in the equipment table and 46.915 bara in the calculation (TRACEABILITY C2).**
   Cosmetic on the 0.852 MW duty; the datasheet should carry 46.9.
9. **The 18.6 MW lower bound of the R2 steam band is not traceable (TRACEABILITY C4).** 3.5–4.0 GJ/t on
   20.137 t/h is 19.6–22.4 MW. The HAZOP uses 16.781 MW at 3.0 GJ/t and 22.374 MW at 4.0 GJ/t (row HAZ-34).
10. **Provenance honesty.** `core_h2_results.json` is marked `executed: false` and `field_results.json` records
    that the interpreter run was refused; both state that the numbers came from individual `azoth_calc` calls.
    That is consistent with the package, but it means a re-run is a fresh verification, not a repeat of a stored
    one. Every relief and PSV row additionally carries `RANGE_CHECK_SKIPPED`, which is "never checked", not
    "passed".

## 9. Hydrogen-specific findings

- **Screening, and labelled as such.** The 31.9 m LFL contour, 46.8 m half-LFL, 68.6 m³ cloud and 5.40 m to
  4.73 kW/m² (`process.gas_dispersion`, `process.jet_fire`) are **SCREENING**. The Gaussian branch was selected
  on a density ratio of 0.070 — the model knows the release is buoyant and then models it as a neutral
  ground-level point source. The radiative fraction of 0.20 is the class's natural-gas example and overstates a
  low-soot H₂ flame, so the 5.40 m is conservative in the one dimension that does not govern.
- **The design envelope is the detonable cloud, not a radiation contour.** 4–75 vol% flammable, 18–59 vol%
  detonable, 0.017 mJ minimum ignition energy, 585 °C autoignition. No azoth model covers detonation, confined
  explosion or ignition probability; layout needs CFD with a buoyancy-aware model plus UV/IR detection
  (row HAZ-58).
- **Negative Joule-Thomson.** At 313.15 K the fluid is 111 K above the 202 K inversion temperature, so hydrogen
  warms on throttling: a leak does not chill the pipe and does not form a liquid. There is no JT coefficient id
  in azoth (`core_h2_results.joule_thomson`, ASSUMPTION) and the quantified rise is an action, not a number here.
- **Embrittlement and permeation.** ASME B31.12 material and hardness rules govern the 70 barg export and the
  PSA cycling; the analyser house and the compressor enclosure are the critical spaces for permeation. This is
  code compliance, not a calculation — no id exists (rows HAZ-39, HAZ-40, HAZ-58).
- **Cycling.** 2 min = 262 800 cycles/y per bed, 5.256 × 10⁶ over 20 years. B31.12 and VIII-2 Part 5 are named
  as required and are not in the package (row HAZ-40).
- **Inventory.** 74.5 kg in the 70 barg section (4 in × 500 m plus a 10 m³ buffer), so a rupture is a finite gas
  jet, not a flashing liquid; the line velocity is 12.81 m/s in 4 in and 5.64 m/s in 6 in, both inside the
  20–30 m/s screening limit, with 0.36 bar/500 m of drop (0.50 % of 71 bar). The 70 barg line is not a
  hydraulics problem; it is a materials, detection and relief problem.

## 10. Actions by owner

| Owner (as written in the row) | Rows | Character of the work |
|---|---|---|
| Process | 28 | mostly "calculate X" — S/C boundary, tower hydraulics, flue duty, mol sieve, LP steam source, CO₂ stages |
| Safety | 15 | relief register, flare, detection, ESD, cause-and-effect, tube rupture |
| Process / vendor | 4 | ZnO life, LTS minimum temperature, absorber flooding data, reclaimer |
| Vendor / process | 2 | HSS/degradation guarantee, SO₂ and reclaim basis |
| Process / E&I | 2 | fuel trip, ID-fan trip |
| Mechanical / vendor | 2 | tube life, PSA fatigue |
| Safety / E&I | 1 | hard-wired steam trip |
| Process / mechanical | 1 | E-103 leak case |
| Mechanical | 1 | low-temperature steel |
| E&I | 1 | fail-safe positions |
| E&I / safety | 1 | power-loss ESD |
| PVT | 1 | store siting and injectivity |
| **Total** | **59** | 43 of 59 are owned by Process or Safety alone |

Fourteen rows carry the status "Open – calculation required" because the package contains no number for the
quantity concerned (HAZ-06, 07, 11, 23, 24, 25, 30, 31, 36, 42, 44, 46, 55, 57). A further set of FEED and
safety-case rows contains a calculation inside a wider action — the E-orifice check against fire and leak in
HAZ-39, the flue-path pressure profile in HAZ-16 and the LP steam balance in HAZ-53 being the three that matter
most. They are marked in the row so a later gate can check that the calculation was done, not merely promised.

## 11. Close-out table

| Row | Node | Deviation (short) | S | L | Risk | Basis | Owner | Status |
|---|---|---|---|---|---|---|---|---|
| HAZ-01 | 1 | No NG flow | S2 | L3 | medium | – | Process | Open – FEED |
| HAZ-02 | 1 | Gate pressure above 40 barg | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-03 | 1 | Gate pressure below 25 bara (K-100) | S3 | L2 | medium | – | Process | Open – requirement |
| HAZ-04 | 1 | NG over-rate | S3 | L2 | medium | – | Process | Open – FEED |
| HAZ-05 | 1 | Sulphur breakthrough | S3 | L3 | high | – | Process / vendor | Open – vendor data |
| HAZ-06 | 1 | Water/hydrate in NG | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-07 | 2 | S/C below 3.0 | S4 | L2 | high | – | Process | Open – calculation |
| HAZ-08 | 2 | Total steam loss | S4 | L3 | high | – | Safety / E&I | Open – safety case |
| HAZ-09 | 2 | Tube temperature | S4 | L2 | high | – | Mechanical / vendor | Open – vendor data |
| HAZ-10 | 2 | Reformer over-pressure | S3 | L2 | medium | – | Safety | Open – safety case |
| HAZ-11 | 2 | 60 % turndown | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-12 | 2 | Water/syngas in feed (E-103) | S3 | L2 | medium | – | Process / mechanical | Open – FEED |
| HAZ-13 | 2 | Heat integration lost | S4 | L2 | high | **90 %, 2.0 t/h** | Process | Open – basis change |
| HAZ-14 | 3 | Fuel over-flow | S4 | L2 | high | – | Process / E&I | Open – FEED |
| HAZ-15 | 3 | Flame-out | S4 | L3 | high | – | Safety | Open – safety case |
| HAZ-16 | 3 | Air/ID fan loss | S4 | L2 | high | – | Process / E&I | Open – FEED |
| HAZ-17 | 3 | Convection/stack temperature | S3 | L2 | medium | – | Process | Open – FEED |
| HAZ-18 | 3 | Tail-gas composition | S3 | L3 | high | **90 %** | Process | Open – basis change |
| HAZ-19 | 4 | HTS over-temperature | S2 | L3 | medium | – | Process | Open – vendor data |
| HAZ-20 | 4 | LTS under-temperature | S3 | L2 | medium | – | Process / vendor | Open – vendor data |
| HAZ-21 | 4 | V-102 high level | S3 | L3 | high | – | Process | Open – FEED |
| HAZ-22 | 4 | V-102 low level | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-23 | 4 | WGS bed bypass / CO slip | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-24 | 5 | Syngas solvent loss | S4 | L3 | high | – | Process | Open – calculation |
| HAZ-25 | 5 | Syngas over-flow | S3 | L2 | medium | – | Process / vendor | Open – calculation |
| HAZ-26 | 5 | Absorber over-temperature | S2 | L3 | medium | – | Process | Open – FEED |
| HAZ-27 | 5 | T-101 over-pressure | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-28 | 5 | Foaming / HSS | S3 | L3 | high | – | Vendor / process | Open – vendor data |
| HAZ-29 | 5 | Rich amine reverse flow | S3 | L2 | medium | – | Process | Open – FEED |
| HAZ-30 | 6 | Flue solvent loss | S4 | L3 | high | **90 %** | Process | Open – calculation |
| HAZ-31 | 6 | Flue over-flow | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-32 | 6 | Flue over-temperature | S2 | L3 | medium | – | Process | Open – FEED |
| HAZ-33 | 6 | O2/NOx/SO2 | S3 | L2 | medium | – | Vendor / process | Open – vendor data |
| HAZ-34 | 6 | Flue CO2 above design | S4 | L3 | high | **90 %** | Process | Open – basis change |
| HAZ-35 | 7 | PSA over-pressure | S3 | L2 | medium | – | Safety | Open – safety case |
| HAZ-36 | 7 | PSA under-pressure | S3 | L3 | high | – | Process | Open – calculation |
| HAZ-37 | 7 | CO2/H2O breakthrough | S4 | L2 | high | – | Process | Open – FEED |
| HAZ-38 | 7 | Bed out / recovery 0.85 | S4 | L2 | high | **2.0 t/h** | Process / vendor | Open – basis change |
| HAZ-39 | 7 | H2 export over-pressure | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-40 | 7 | PSA cycling fatigue | S3 | L3 | high | – | Mechanical / vendor | Open – vendor data |
| HAZ-41 | 8 | CO2 stage over-pressure | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-42 | 8 | Intercooler failure | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-43 | 8 | Water past V-201 | S4 | L2 | high | **110 barg** | Process | Open – basis change |
| HAZ-44 | 8 | Non-condensables | S3 | L2 | medium | – | Process | Open – calculation |
| HAZ-45 | 8 | V-305 high level | S3 | L3 | high | – | Process | Open – FEED |
| HAZ-46 | 8 | JT letdown / dry ice | S4 | L2 | high | – | Mechanical | Open – calculation |
| HAZ-47 | 8 | Store injectivity | S4 | L2 | high | **110 barg** | PVT | Open – basis change |
| HAZ-48 | 9 | Drum low level | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-49 | 9 | BFW loss | S4 | L3 | high | – | Process | Open – FEED |
| HAZ-50 | 9 | Cooling-water loss | S3 | L3 | high | – | Process | Open – FEED |
| HAZ-51 | 9 | Instrument air loss | S3 | L3 | high | – | E&I | Open – FEED |
| HAZ-52 | 9 | Power import loss | S4 | L3 | high | – | E&I / safety | Open – safety case |
| HAZ-53 | 9 | LP reboiler steam | S3 | L3 | high | **90 %** | Process | Open – basis change |
| HAZ-54 | 10 | V-302 no orifice | S4 | L2 | high | **relief case** | Safety | Open – safety case |
| HAZ-55 | 10 | Flare header load | S4 | L2 | high | **relief case** | Safety | Open – calculation |
| HAZ-56 | 10 | CO2 dense-phase relief | S4 | L2 | high | **relief case, 110 barg** | Safety | Open – safety case |
| HAZ-57 | 10 | V-304 E orifice unchecked | S4 | L2 | high | **relief case, 70 barg** | Safety | Open – calculation |
| HAZ-58 | 10 | H2 release undetected | S4 | L2 | high | – | Safety | Open – safety case |
| HAZ-59 | 10 | Shutdown/depressurisation | S3 | L2 | medium | – | Safety | Open – safety case |

"Open – basis change" marks a row whose action cannot be closed inside the frozen basis: the basis statement
itself has to change (capture split, product rate, LP steam, store, export specification). Seven rows carry it
(HAZ-13, 18, 34, 38, 43, 47, 53); they are for the design team and its client, not for a calculation. The other
five of the twelve — HAZ-30, 54, 55, 56 and 57 — can close with a calculation or a device selection inside the
present basis.

## 12. Limits of this HAZOP

- **No new calculation.** Every number is a package number. Where the package is silent — the V-304 fire case,
  the flare capacity, the JT letdown, the minimum solvent circulation, the carbon-formation boundary, the SO₂
  from the fuel, the store injectivity — the row asks for the calculation and does not supply one.
- **No detonation, embrittlement, permeation, amine-kinetics, PSA or combustion model exists in azoth.** Those
  rows are assessments or vendor guarantees and are labelled as such.
- **No layout or detector-placement conclusion is drawn.** The H₂ distances are screening, in the wrong shape
  and in the wrong dimension; CFD plus UV/IR coverage is the route.
- **Hand-basis equipment is not verified.** V-101, V-102, T-101, T-103, E-103 and the reclaimer rest on
  Souders-Brown or superficial-velocity assumptions. A HAZOP that treats those sizes as fixed is treating an
  assumption as a design.
- **The relief numbers are screening with range checks skipped.** Nothing here is a design orifice, a flare
  size or an SIL target.

## 13. Verification record

The arithmetic checks made while reading the package, so a later gate can repeat them:

| Check | Result |
|---|---|
| 2.0 t/h H₂ = 0.5556 kg/s | consistent with the V-304 relief load |
| 271.79 mol/s × 2.016 g/mol | 1.9725 t/h — the modelled 1.973 t/h and the −1.4 % closure |
| 11.863 + 8.274 t/h | 20.137 t/h total CO₂ |
| 90 % of 20.137 | 18.123 captured / 2.014 emitted t/h |
| 18.123 − 11.863 = 6.260; 6.260 / 8.274 | 75.7 % flue removal required |
| 52.22 mol/s × 44.01 | 8.274 t/h flue CO₂ |
| 20.4465 mol C/s × 44.01 | 3.239 t/h tail-gas carbon; 5.035 + 3.239 = 8.274 |
| 0.09088 × 101.325 kPa | 9.21 kPa dry pCO₂ |
| 16.781 MW at 3.0 GJ/t on 20.137 t/h | 60.41 GJ/h = 16.78 MW; 28.23 t/h at 2.14 GJ/t |
| 29.578 / 0.80 | 36.973 MW fired |
| 48.286 − 16.781 − 4.37 | 27.135 MW left for the reformer |
| 57.229 − 48.286 | −8.943 MW |
| 25.0 + 23.286 | 48.286 MW gross |
| 7.2366 kg/s × 3600 | 26 052 kg/h |
| 18.124 t/h / 806.364 kg/m³ | 22.47 m³/h |
| 109.837 − 59.464 | 50.373 bar dense-phase margin |
| 19.546 − 16.603 | −2.944 bar injectivity margin |
| 8760 h × 3600 / 120 s | 262 800 cycles/y per bed |
| 134.46 mol/s × 18.015 g/mol | 8.72 t/h, **not** 2.4222 t/h — the hmb unit label is wrong (§8.1) |
| 4 in sch 40: 12.81 m/s, 0.357 bar/500 m | 0.50 % of 71 bar; inside the 20–30 m/s screening limit |

Every azoth row quoted in the worksheet is `partially_verified`; the relief and PSV rows additionally carry
`RANGE_CHECK_SKIPPED`. Per the provenance rule, a skipped check is not a passed check, and a partially verified
screening value is not a design deliverable.

## 14. Rev B close-out addendum

### 14.1 This HAZOP ran on the 100 MW basis

Every row, load, duty and consequence in this report and in `worksheet.json` was evaluated on the **100 MW
frozen basis**: 7.408 t/h of gas, 75/25 process/fuel split, 52.98 MW fired, 2.0 t/h declared and 1.973 t/h
modelled, 18.12 t/h of CO₂ captured. That is the basis the worksheet records, and the rows are unchanged.

Rev B solves the basis at **111.30 MW total gas (8.24 t/h)** for 2.0 t/h at 90 % capture (demand = budget =
58.87 MW, fired 55.20 MW, 22.42 / 20.18 / 2.24 t/h of CO₂ produced / captured / emitted). The HAZOP is
therefore **not a re-run**: the method, the 10 node boundaries, the 59 rows, the severities, the likelihoods
and the findings stand. What changes is the size of the numbers behind eight nodes, and those rows need
**re-examination at 111.30 MW**, in this order:

| Node | Rows | What must be re-examined at 111.30 MW |
|---|---|---|
| 2 — reformer | HAZ-04, 07, 09, 11, 13 | fired duty 52.98 → 55.20 MW; tube duty, turndown and the S/C boundary scale with it |
| 3 — fuel, burners, flue | HAZ-14, 16, 17, 18 | tail gas 23.61 MW, flue CO₂ 8.27 → 10.39 t/h, fuel gas 25 → 35.27 MW, flue temperature profile |
| 5 — syngas amine | HAZ-24, 25, 27, 30 | syngas CO₂ 11.86 → 12.03 t/h; the V-302 load is unchanged in kind but moves with the gas rate |
| 6 — flue amine | HAZ-30, 31, 32, 33, 34 | 10.39 t/h flue CO₂, 78.4 % removal, 8.66 MW flue reboiler, absorber and blower capacity |
| 7 — PSA and H₂ | HAZ-35, 36, 38, 39, 40 | 2.000 t/h product at 0.90 recovery; V-304 E orifice checked against the new rate |
| 8 — CO₂ train | HAZ-41, 42, 43, 44, 45, 46 | 22.42 t/h through four stages, 1.79 MW; mol-sieve and dense-phase relief loads |
| 9 — utilities | HAZ-48, 49, 50, 52, 53 | LP reboiler steam 28.2 → 30.8 t/h; BFW, cooling water and power at 3.68 MW |
| 10 — relief and flare | HAZ-54, 55, 56, 57 | the LP header sum and the V-302 load at the solved rate |

Nodes 1 (NG reception) and 4 (shift and condensate) do not change: their rows are set by composition and by
equipment that scales with the feed, not by the gas rate. The worksheet `basis` field on every row names the
source the row rests on, and the Rev B values are in `model/basis_solve.json` and `hazop/basis.md` §"Rev B
basis change".

### 14.2 V-302 is carried open with no orifice, and here is why

The governing relief case of the train is blocked outlet on the syngas absorber (T-101, relief tag V-302):
**6.681 kg/s of two-phase fluid at 37.41 bara and 313.15 K**, from `process.blocked_outlet_relief`, 8.6 times
the largest fire case. It has a load and **no orifice**, and that is the package's stated position rather
than an omission.

**Why the API 520 gas equation does not apply.** The relieving stream is not a gas. At 37.41 bara and
313.15 K the flash gives a vapour fraction of 0.748, so 25 % of the mass is liquid; the API 520 gas form
assumes a single-phase ideal-gas expansion with a gas isentropic exponent, and neither holds. The port says
so itself: `process.blocked_outlet_relief` publishes an isentropic exponent of **260 574** — a two-phase
number where a gas kappa of order 1 belongs. Sizing on it would produce a number, not a device.

**Why no two-phase method was used.** A defensible two-phase sizing needs an omega method (Leung) or an
homogeneous-equilibrium/equal-enthalpy model with mixture properties at the relieving state. azoth has no
such id with provenance: there is no omega parameter, no HEM/HEE closure and no two-phase nozzle
discharge model at this commit, and the screening `process.psv_sizing` is a gas/steam form. Inventing the
exponent, or fitting one to the port's two-phase output, is exactly the "presented a number it could not
derive" failure the provenance rule forbids.

**What would close it.** Two routes, both outside this package:

1. a **knockout drum** ahead of the PSV (V-306, 0.9 m × 3.5 m T/T at 40 barg, costed in
   `hazop/design_changes_safety.md`) that makes the relieving stream a gas so the API 520 form becomes
   valid, with the drum's own liquid relief case added; or
2. an **omega-method sizing on vendor or published data**, supplied as a calculation with its own
   provenance, and reviewed before the device is specified.

Until one of them is chosen and reviewed, **V-302 carries no credited overpressure protection** — finding 3
of §1 and row HAZ-54. The LP flare header load of 7.237 kg/s (HAZ-55) depends on this case and inherits the
same status.
