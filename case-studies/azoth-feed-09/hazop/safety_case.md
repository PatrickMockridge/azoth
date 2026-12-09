# AZ-FEED-09 safety case — relief, flare and the H2-specific gaps (Rev B)

Rev B · 9 December 2026 · 100 MW SMR + CCS · onshore north-east Scotland · screening/FEED,
not for construction.  Supersedes Rev A: it closes the two findings Rev A carried as open
(HAZ-54 has a device, HAZ-55 has a flare case) and corrects the tag register.

Basis: `model/feed09_basis.json` (frozen) and `hazop/worksheet.json` rows HAZ-40, 54, 55,
56, 57, 58.  Every number carries a `calc_id` from `model/relief_results.json` or
`model/consequence_results.json`; every id is `partially_verified` and every result line
says "screening value, not a design deliverable".  `RANGE_CHECK_SKIPPED` on any sizing row
means the port never ran its own range assertions — "never checked", not "passed".

**Headline.** The governing relief case of the train is still V-302, the absorber / PSA
feed blocked outlet, but it is no longer unsized: a knockout drum (V-306) ahead of the PSV
removes 8.73 t/h of water and the vapour-only PSV is a **K orifice** at 4.256 kg/s.  The
LP flare header (DN300) carries **4.812 kg/s**, not 7.237, at a back pressure of 1.60 bara
(1.7 % of set) and Mach 0.17; the flare releases **163.9 MW** and the API 537 point source
puts **198.8 W/m² at 100 m** with **zero sterile radius** at 1.58–9.46 kW/m².  V-304's
**fire case** governs that tag and the E orifice cannot be retained (**G**, 0.503 in²).
X-301 stays a vendor-qualified dense-phase device: both API 520 branches answer the
smallest orifice on the ladder with a capacity 65–88× the leak, which is the proof that
neither branch belongs there.

## 1. The governing case, and the route that closes it (HAZ-54)

The blocked outlet of V-302 relieves the full syngas inflow, **6.681 kg/s (24.05 t/h) at
37.41 bara / 313.15 K**, as a **two-phase** fluid.  The port publishes a two-phase
isentropic exponent of 260 574 where a gas kappa is expected, so the API 520 gas equation
must not be applied to that mixture.

Two routes were available and the FEED had to choose.  **Route A — a knockout drum ahead
of the PSV — is adopted.**  The flash at the relieving state is the reason
(`eos.pt_flash`): **74.73 mol% vapour over a liquid that is 99.996 mol% water**.  There is
a liquid phase to remove, and the vapour left behind is a gas with its own properties.

**Route B — the omega method on the mixture — is rejected** on three counts:

1. *Evidence.*  The `two_phase` branch needs a mixture latent heat and a liquid heat
   capacity at the relieving state.  No azoth id sources either for this water/CO2/H2/CH4/CO
   mixture; any value would be invented.
2. *Requirement.*  The same spec states the `two_phase` branch publishes `required_area`
   only and selects no orifice, so it cannot choose hardware at all.
3. *Applicability.*  One omega with one latent heat cannot represent a multicomponent
   condensing mixture, and 134.6 mol/s (8.73 t/h) of the relieving mass is liquid water
   that the LP flare header and tip are not designed to take.

| Item | Value | `calc_id` |
|---|---|---|
| Relieving state | 37.41 bara / 313.15 K | `eos.pt_flash` |
| Vapour fraction | 74.73 mol% (liquid 99.996 mol% water) | `eos.pt_flash` |
| V-306 drum | **D 1.81 m × 3.62 m T/T** | `process.separator` |
| Drum vapour / liquid | 398.09 mol/s / 134.61 mol/s (8.73 t/h water) | `process.separator` |
| Vapour-only load | **4.256 kg/s**, Z 0.9936, kappa 1.3971, M 0.010691 kg/mol | `process.blocked_outlet_relief` |
| V-302 PSV | **K orifice**, 1.2989 in² required / 1.838 in² selected | `process.psv_sizing` |

The drum's liquid outlet closes to 8.73 t/h against the basis condensate 8.72 t/h — a
consistency check that passes.  Two caveats travel with the vessel: the port's
`vessel_volume` field reads 2 m³ while its own diameter and length give 9.29 m³, and
`design_wall_thickness` and every weight are zero because `auto_size` does not run the
mechanical design.  The drum is quoted at its diameter and length, not at that field.

## 2. The flare and the header (HAZ-55)

The package previously contained **no flare capacity, back-pressure or radiation result at
all** — `field_results` records "no azoth flare-package kind" and carries a cost allowance
instead.  That gap is now closed for the engineering numbers.

The simultaneous load is **4.812 kg/s** (17 323 kg/h): V-302's drum vapour (4.256) plus
V-304's blocked outlet (0.556).  V-301 is the same stream in series and is not simultaneous;
the fire cases are single worst cases per API 521 and are not summed.

| Quantity | Value | `calc_id` |
|---|---|---|
| Header | DN300, 150 m + 4 × 30 L/D bends (186 m equivalent) | `process.pipe` |
| Pressure drop at 4.812 kg/s | 0.400 bar (2.0 → 1.6004 bara) | `process.pipe` |
| Back pressure at the PSV outlet | **1.60 bara** = 0.59 bar gauge: 1.7 % of V-302's 34.1 bara set, 2.2 % of V-301's 27.5 bara set | `process.pipe` |
| Header Mach | **0.17** (124.1 m/s over 710.2 m/s) | `eos.sound_speed` + arithmetic |
| Flare duty | **163.9 MW** at 4.7745 kg/s of priceable gas | `process.flare` |
| Tip | 0.6 m, exit velocity 51.6 m/s | `process.flare` |
| Radiation at 30 m | **843.7 W/m²** | `process.api537_flare_flame_model` |
| Radiation at 100 m | **198.8 W/m²** | `process.api537_flare_flame_model` |
| Sterile radius, 1.58–9.46 kW/m² | **0 m at every target** | `process.api537_flare_flame_model` |

**The zero sterile radius is a model property, not a plot boundary.**  The API 537 point
source places the flame centre at 43.8 m (30 m stack + half of a 27.5 m flame); the
1.58 kW/m² sphere has a 38.6 m radius and does not reach the ground, and the flux at the
stack base is 843.7 W/m².  A 164 MW flare with a 27.5 m flame needs a multi-point or CFD
assessment and a stack-height decision before any plot boundary is set against it.  Noise
is the live hazard at close range: 106.4 dB at 30 m.

Two limitations are stated rather than hidden.  ISO 6976 has no row for CO, so the flare
gas is the fraction the standard can price — hydrogen, methane and CO2, 4.7745 kg/s of the
4.812 — and the duty is 0.8 % low on that account.  And `process.real_gas_fanno_release`
refused its `upstream_z` input three times, so the Mach number is arithmetic (mass flow
over an ideal-gas density at 2 bara over the header area, over the azoth sound speed); at
0.17 against a 0.5 criterion there is a factor of three of margin and the density
assumption cannot change the verdict.

## 3. V-304: the fire case governs, and the E orifice cannot be retained (HAZ-57)

The E orifice was sized on the blocked outlet alone.  Both process cases fit inside it: its
capacity at 85.81 bara is **0.6265 kg/s** against the 0.5556 kg/s blocked outlet and the
0.117 kg/s leak.  The fire case does not.

V-304 is a gas-filled H2 buffer, so the fire case is **gas expansion**, not a boiling
liquid: hydrogen has no latent heat at 313 K.  The API 521 fire heat input over the exposed
shell is 765.3 kW (backed out of `process.fire_case_relief` at its published 350 kJ/kg),
and the peak rate is Q/(cp·50 K) = **1.0546 kg/s** with cp 14 512 J/(kg·K).

| Case | Number | `calc_id` |
|---|---|---|
| Fire heat input, 33.3 m² shell | 765.3 kW (23.0 kW/m²) | `process.fire_case_relief` |
| Fire sizing, 21 % overpressure | 0.3274 in² → **G (0.503 in²)** | `process.psv_fire_sizing` |
| Governing-case study (outlet / fire / leak) | fire governs, 1.0546 kg/s, F 0.307 in² at 0.2999 required, capacity 1.0795 kg/s | `process.overpressure_protection_study` |
| E orifice capacity | 0.6265 kg/s | `process.psv_sizing` |

**Selected: G (0.503 in²).**  The study would accept F (0.307 in²) but F leaves 2 % margin
on 0.2999 in² required and does not carry the fire-specific screen's one-minute 60 K
heat-up; F is not a margin, so G is the selection and the E is withdrawn.

The 33.3 m² is an **ASSUMPTION** — 10 m³ buffer, D 1.2 m × 8.84 m T/T, whole shell, with
the basis freezing no V-304 geometry.  It is the one number that decides F versus G: at
16.7 m² the fire load halves and the E would hold.  Freezing the buffer geometry is the
open action, not a re-siting of the conclusion.

## 4. X-301, and the tag register (HAZ-56)

At 134.2 bara the export stream is **840.3 kg/m³ with Z 0.307** (`eos.co2_srk_density`), and
a 0.1 % check-valve leak at 122.1 bara reports **kappa 14.30 and Z 0.254**
(`process.check_valve_leak_relief`) — wrong by a factor of 11 in the exponent and 4 in Z
against an ideal-gas sizing.  Below the triple point (5.18 bar / 216.6 K) any discharge to
atmosphere deposits dry ice in the tailpipe, the device outlet and the flare tip.

The quantitative case for refusing an API 520 area is the pair of branch runs.  Fed the
port's own dense-phase properties, the **gas** branch asks for 0.001255 in² and the
**liquid** branch 0.001675 in²; both select the smallest orifice on the ladder, D, with an
implied capacity of **9.19 and 6.89 kg/s** for a **0.105 kg/s** leak — 65–88× the demand.
Neither branch discriminates at this state.

**Device: a rupture disc (set 122.1 bara) plus a restriction orifice, or a
vendor-qualified dense-phase PSV** — a FEED decision on vendor data, with a downstream
dry-ice and cold-temperature assessment, and **not routed to the LP flare**.  This package
specifies the device; it does not size it.

**Tag register fix.**  One tag cannot be both a 1.7 bara drum and a 50 barg sieve:

| Tag | Service | Device |
|---|---|---|
| **V-305** | CO2 compressor suction drum, 1.7–1.9 bara | PSV set 2.5 bara, **K orifice** (1.838 in²), fire case, vents locally to atmosphere — **not** on the LP header |
| **V-307** (new) | CO2 mol-sieve dehydration, V-201, 50 barg design (51.01 bara) | **thermal relief**, set 50 barg, for a blocked-in regeneration |

K-203 discharges at 40.1 bara into a 51.01 bara set, so the sieve has no credible
blocked-outlet demand and its device is a thermal relief, not a process PSV.  V-305 moving
off the header is also why its 0.776 kg/s fire case is absent from the 4.812 kg/s sum.

## 5. The H2 envelope (HAZ-58)

The 6.35 mm hole on the 71 bara export line releases **0.117 kg/s** (421 kg/h).  The 25 mm
upper bracket releases **1.811 kg/s**.

| Quantity (SCREENING) | 6.35 mm hole | 25 mm hole | `calc_id` |
|---|---|---|---|
| Distance to LFL 4 vol% | **31.9 m** | **139.0 m** | `process.gas_dispersion` |
| Distance to half-LFL | 46.8 m | 200.8 m | `process.gas_dispersion` |
| Flammable cloud | 68.6 m³ | 7 993 m³ | `process.gas_dispersion` |
| Distance to 4.73 kW/m² | 5.40 m (package `process.jet_fire`) | — | `process.jet_fire` |

**Neither distance is a layout distance.**  The Gaussian model has no buoyant-rise term: it
knows the release is buoyant (source density 0.0852 against air 1.225) and still models it
as a neutral ground-level point source, so the contour is the wrong shape.  Radiation is
not the design parameter either — an H2 flame is nearly invisible and radiates little, so
the 5.40 m to 4.73 kW/m² is conservative in a dimension that does not govern.  The design
envelope is the **detonable 18–59 vol% cloud at 0.017 mJ**, which no azoth model contains.

**Detection and layout philosophy** (a specification, not a calculation):

- **UV/IR flame detection** is the primary protection, because the flame is nearly
  invisible and a radiation contour cannot see it.  Coverage of the analyser house, the
  compressor enclosure and the PSA valve skid is a vendor layout.
- **H2 point detection at the high point** of every enclosure and along the export line —
  the gas is 14× lighter than air, so it collects high; 1oo2 voting.
- **CO2 point detection low** in the compressor enclosure, suction-drum area and analyser
  house, with ventilation drawn from the bottom; CO2 is denser than air and asphyxiant, and
  the 806 kg/m³ dense phase makes that building the worst confined space on the plant.
- **Ventilation and hazardous-area classification**: IEC 60079 zone 2 for the enclosures,
  zone 1 at the compressor seals and the PSA valve skid, with bonding and grounding for a
  0.017 mJ minimum ignition energy.  Permeation through gaskets and polymers sets the
  ventilation basis.
- **Exclusion zones from the screening distances, with the caveat**: the 31.9 m and 139.0 m
  contours bound the *scope* of the CFD study; they do not set the fence.  The zones come
  from CFD dispersion with a buoyancy-aware model, covering both hole sizes at D5 and F2
  stability, in open and enclosure configurations, with the detonable range and an
  ignition-probability screen.

No azoth id covers detonation, confined explosion, ignition probability, embrittlement or
permeation.  Those are assessments and vendor guarantees, and they are labelled as such.

## 6. PSA fast cycling (HAZ-40)

The 2 min cycle is **262 800 pressure swings per year per bed** (5.256 × 10⁶ over 20 years)
at 35 barg design.  There is no fatigue model in azoth and none is claimed.  The
**ASME VIII-2 Part 5 and ASME B31.12 cyclic assessment is a vendor deliverable**, and the
cycle basis — 2 min, 262 800 cycles/y, 20-year design life, 35 barg design — must appear on
the bed datasheet and in the valve datasheet, with a valve maintenance interval tied to it.
The PSA performance guarantee covers recovery and purity, not cycle life; the fatigue
assessment is a separate deliverable.

## 7. What is screening, what is an assumption

**Screening (`partially_verified`, not a design value).**  Every row of
`model/relief_results.json` and `model/consequence_results.json`: all relief loads and
areas, the drum size, the header, the flare duty and radiation, the dense-phase states and
the H2 distances.

**ASSUMPTION (no azoth id, or a study choice).**

| # | Assumption | Source |
|---|---|---|
| A2 | PSV set = design pressure = 1.10 × operating; 10 % accumulation non-fire, 21 % fire | API 521/520 practice; no vessel design pressure in the basis |
| — | V-304 is a 10 m³ buffer, D 1.2 × 8.84 m T/T, 33.3 m² exposed shell | study choice; decides F versus G |
| — | V-306 drum sized on `auto_size` at safety 1.2, 60 s retention, 3 mm CA | study choice |
| — | Header DN300, 150 m + 4 × 30 L/D bends, flare base 1.20 bara | study choice |
| — | Flare radiant fraction 0.18, stack 30 m, tip 0.6 m, wind 2 m/s | class defaults / study choice |
| — | Header-gas density from the ideal gas at 2 bara (Z ≈ 1) | the Fanno id could not run |
| — | 6.35 mm and 25 mm holes on the H2 export line | study choice / FEED bracket |
| — | PSA 2 min cycle, 262 800 cycles/y | study choice |
| — | X-301 device = rupture disc + RO or vendor-qualified dense-phase PSV | screening recommendation on vendor data |

**Gaps reported, not filled:** no two-phase mixture property id at the V-302 relieving
state (which is why the route is a drum); no flare-package cost model; no ISO 6976 row for
CO; no detonation, embrittlement, permeation or PSA fatigue model.  Each is carried as an
assumption or an open item rather than as an invented number.

## 8. Verification record

| Check | Result |
|---|---|
| Flash vapour + liquid mass | 4.256 + 2.425 = 6.681 kg/s — closes |
| Liquid 134.606 mol/s × 18.015 g/mol | 8.73 t/h against the basis 8.72 t/h — closes |
| Vapour mass from y | 398.088 mol/s × 0.010691 kg/mol = 4.256 kg/s — closes |
| Simultaneous load | 4.256 + 0.556 = 4.812 kg/s = 17 323 kg/h |
| Header back pressure | 1.60 bara = 1.7 % of 34.1 bara set (limit 10 %) |
| Header Mach | 124.1 / 710.2 = 0.17 (limit 0.5) |
| Fire peak | 765.3 kW / (14 512 × 50) = 1.0546 kg/s |
| E capacity vs process cases | 0.6265 > 0.5556 and > 0.117 kg/s — both fit; the fire does not |
| X-301 gas vs liquid branch | 0.001255 vs 0.001675 in², capacities 9.19 vs 6.89 kg/s for 0.105 kg/s |
| V-306 geometry vs the port's `vessel_volume` | π/4 × 1.81² × 3.62 = 9.29 m³ against the field's 2 m³ — field flagged, geometry quoted |
| Flare ¼πr² at the 1.58 kW/m² sphere | √(29.5 MW/(4π × 1580)) = 38.6 m < 43.8 m centre height — hence radius 0 |
