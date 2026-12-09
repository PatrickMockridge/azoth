# AZ-FEED-09 — Blue hydrogen FEED engineering report

Rev B · 9 December 2026 · SMR + CCS · St Fergus / Peterhead, north-east Scotland
Screening/FEED study, not for construction · issued after an independent 10-node HAZOP

## 1. Executive summary

A fired-SMR blue hydrogen plant produces **2.000 t/h of 99.97 mol% H₂ at 70 barg, 40 °C** and captures
**20.17 t/h of CO₂ at 90 % overall**, exported as dense phase at 110 barg, 20 °C. It burns **111.30 MW
(8.24 t/h) of natural gas**, of which 5.63 t/h is reformer feed and 2.61 t/h is fuel. The reformer
furnace fires 55.20 MW and the plant closes with a zero energy margin at 3.0 GJ/t of amine duty. The
overall LHV efficiency is **59.9 %**.

Rev B exists because the frozen 100 MW premise does not hold 2.0 t/h at 90 % capture. The solve in
[`model/basis_solve.json`](../model/basis_solve.json) holds the product and the capture, moves the gas
rate, and finds the root at 111.30 MW. Held at 100 MW the same model closes at **1.795 t/h**.

Three findings govern the package:

1. **The energy closure is a line, not a point.** The reformer island, the amine reboiler coil and the
   CO₂ compression all scale with throughput, so demand equals budget along a line of 59.9 % LHV
   efficiency. 2.0 t/h sits at 111.30 MW and 100 MW sits at 1.795 t/h; neither is a special case. The
   frozen basis implied 65.8 %, which was an allocation of 75/25 gas between process and fuel, not a
   closure of the island.
2. **The flue-gas amine is the largest single steam and equipment item behind the 90 %.** The methane
   slip (19.89 mol/s) carries 3.28 t/h of carbon into the tail gas and the burners, so the flue amine
   sees **10.39 t/h** of CO₂, not the 5.03 t/h a 75/25 carbon allocation implies, and it must remove
   **78.4 %** of it. At 3.0 GJ/t that is 8.66 MW of reboiler duty on a 9.41 kPa stream — the duty sits
   at the optimistic end of the 2.5–4.0 GJ/t band, and the root moves to 121.5 MW at 4.0 GJ/t.
3. **The governing relief case has no device.** Blocked outlet on the syngas absorber is 6.681 kg/s
   two-phase at 37.41 bara. The API 520 gas equation does not apply: the port returns a two-phase
   isentropic exponent of 260 574, no mixture-property or omega-method id exists in azoth, and a
   knockout drum would change the case rather than size it. V-302 is therefore carried open with **no
   orifice**, and the package states that rather than quoting a gas-sized device.

## 2. Basis

Natural gas 94.0 CH₄ / 4.0 C₂H₆ / 0.8 C₃H₈ / 0.2 n-C₄H₁₀ / 0.6 CO₂ / 0.4 N₂ mol%, 48.6 MJ/kg LHV,
111.30 MW (8.24 t/h): 76.03 MW reformer feed and 35.27 MW fuel, the fuel being external gas plus the
23.61 MW PSA tail gas. SMR 850 °C, 25 bara, S/C 3.0; HTS 350 °C, LTS 200 °C; amine on the shifted
syngas and on the flue gas; PSA 31 bara, 90 % recovery, polishing to 99.97 mol% (ISO 14687:2019 Grade
D). CO₂ 110 barg, 20 °C, dense phase, <50 ppmv H₂O, <0.5 % non-condensables. Standards NORSOK/ISO/EN
where equal or better plus UK HSE, PSR and COMAH. Ambient −15 to 30 °C, cooling water 5–15 °C, 50 Hz.
The concept is frozen from notebook 09 (PR #149); this report changes the gas rate and the product it
carries, and every assumption is in [assumptions.md](../assumptions.md).

**The basis solve.** Demand is the furnace fired duty plus 0.88 MW of H₂ compression, 1.79 MW of CO₂
compression and 1.0 MW of BOP; budget is the external fuel gas plus the tail-gas LHV. Both are linear
in the gas rate once the product is fixed, so the root is one division and one interpolation:

| Total gas (MW) | 100 | 105 | 110 | 115 | **111.30** |
|---|---|---|---|---|---|
| Fired duty (MW) | 52.96 | 53.95 | 54.94 | 55.93 | **55.20** |
| Demand (MW) | 56.45 | 57.52 | 58.59 | 59.67 | **58.87** |
| Budget (MW) | 47.57 | 52.57 | 57.57 | 62.57 | **58.87** |
| Margin (MW) | −8.88 | −4.95 | −1.02 | +2.91 | **0.00** |

The reformer feed for 2.0 t/h is 386.58 mol/s: three `process.gibbs_reactor` rates (381.32, 386.58,
400 mol/s) give 1.973, 2.000 and 2.069 t/h, linear to 0.01 % because the Gibbs stage is homogeneous at
fixed temperature, pressure and composition. The island duties are the rev-B balance with E-103
(4.024 MW) and E-101 (5.700 MW) taken from `process.heater` at that feed.

Three conventions bound the answer and are stated rather than hidden: the 3.68 MW electric load is
charged as 1 MW of gas per MW (importing it puts the root at 108.2 MW); the amine duty is 3.0 GJ/t
(2.5 GJ/t gives 106.8 MW, 4.0 GJ/t gives 121.5 MW); and the island is mean-cp arithmetic around two
azoth exchanger duties (the pure cp reading gives 111.9 MW, +0.5 %).

## 3. Process description

**Reforming.** NG is metered, knocked out (V-101), desulphurised over ZnO (A-101), mixed with recycled
process steam (S/C 3.0) and preheated in E-103 against the effluent and in the convection coil E-106
before the 144 HK40 tubes (R-101) at 850 °C and 25 bara. Gibbs equilibrium gives 540.08 mol/s at
48.0 mol% H₂ and 2.72 mol H₂ per mol CH₄-equivalent. E-101 raises 8.7 t/h of 25 bara steam from the
9.7 MW the effluent releases above the HTS inlet; the balance of the 18.8 t/h reaction steam (6.6 MW)
is fired in the convection coil E-108.

**Shift and knockout.** HTS (Fe-Cr, 350 °C) and LTS (Cu-Zn, 200 °C) take CO conversion to 98.3 %; the
shifted gas is cooled to 40 °C and the condensate is knocked out (V-102) before the amine. **The
methane is inert through the shift** and is carried as a separate stream: a five-species Gibbs solve at
350 °C methanates, which no WGS catalyst does, so the four-species WGS subset is the correct model. The
inert methane later becomes the tail-gas carbon that drives the flue-gas amine size.

**Capture.** The syngas amine (T-101/T-102) removes 12.03 t/h of CO₂ at 31 bara. The dry, CO₂-free gas
goes to the PSA. The tail gas (LHV 23.61 MW, 3.28 t/h of carbon as CH₄ + CO) returns to the reformer
burners and its carbon leaves in the flue. The flue-gas amine (T-103/T-104) therefore treats 10.39 t/h
of CO₂ in a dilute stream (9.41 kPa dry) — the fuel-gas carbon plus the tail-gas carbon — and must
remove **78.4 %** of it for the overall 90 %. A tail-gas recycle to the reformer feed was screened and
rejected: it returns the same carbon to the syngas amine, lifts the product for the same gas, and
breaks the frozen 2.0 t/h concept.

**Purification and export.** PSA at 31 bara, 90 % recovery, 10 beds, 2 min cycle, gives 2.000 t/h from
306.20 mol/s of H₂; a polishing step (deoxo/dryer) reaches 99.97 mol%. Two-stage compression 31 → 46.9
→ 71 bara at 75 % isentropic takes 0.88 MW and discharges at 93 °C. H₂ at 70 barg is Z 1.041,
5.28 kg/m³, 1406 m/s speed of sound — supercritical and less compressible than an ideal gas.

**CO₂ conditioning.** CO₂ is compressed in four stages from 1.9 to 111 bara (1.79 MW, PR cubic,
intercooled to 40 °C), dehydrated in a mol sieve (V-201) to <50 ppmv H₂O at 40 bara, then cooled to
20 °C. The product is 806 kg/m³, Z 0.264, 25.0 m³/h at 20.17 t/h. No export pump is needed; the
200 km line drops 2.33 bar to a 108.7 bara wellhead and the stream stays dense with a 50 bar margin.
Hydrate temperature at 111 bara is 12.5 °C — a 7.5 °C subcooling at the 5 °C seabed, so the
dehydration guarantee is the hydrate barrier.

## 4. Equipment

The equipment table is in [hazop/basis.md](../hazop/basis.md#key-equipment) with tags, duties, sizes,
design P/T and materials. Sizing method and evidence are in `model/equipment_results.json`: reformer
144 tubes (200–250 kW/tube), waste-heat boiler 8.7 t/h at 25 bara, HTS 0.99 m³ at GHSV 4000 h⁻¹,
LTS 1.51 m³ at 2000 h⁻¹, syngas absorber D 1.0 m with 12 m of packing, flue absorber D 3.2 m with
14 m, PSA vendor 10 beds, CO₂ train 4 × 0.35–0.44 MW, mol sieve 2 × 1.6 m³. The reboiler steam is the
largest utility: 18.68 MW at 3.0 GJ/t, delivered as 30.8 t/h of 2.5 bara steam in the convection coil
E-107 (19.85 MW absorbed), which is 2.98 MW more than the flue can carry above a 150 °C stack — the
open item O-3 in [`CLOSEOUT.md`](../CLOSEOUT.md).

## 5. Materials

Carbon steel with 3 mm corrosion allowance for dry syngas and dry CO₂; 316L for the amine loops, wet
CO₂ and the process-gas cooler; HK40/HP40-Mod centrifugally cast tubes in the reformer; ASME B31.12
material and hardness rules for the 70 barg H₂ line; −29 °C minimum metal temperature on the CO₂ line;
ISO 12944 C5-M external coating for the coastal site. No H₂S, so ISO 15156 is not triggered. H₂
embrittlement and permeation are an assessment, not a calculation — azoth has no model.

## 6. Relief and safety

The governing case is blocked outlet on the syngas absorber (6.681 kg/s, two-phase, 37.41 bara); the
LP flare header sums to 7.237 kg/s. The CO₂ compressor suction drum V-305 is fire-governed
(0.776 kg/s) and is protected by a K-orifice PSV (1.84 in², set 2.5 bara). Separately, the
dense-phase CO₂ export (X-301, 134.2 bara, 840 kg/m³) requires a dense-phase-qualified device;
no orifice is claimed for it here. H₂ consequence screening gives 31.9 m
to LFL and 5.40 m to 4.73 kW/m² — **screening only**; the Gaussian model has no buoyancy term and an
H₂ flame is invisible, so layout needs CFD, UV/IR detection and ventilation. The full case is in
[hazop/basis.md](../hazop/basis.md#relief-and-safety-case) and `hazop/safety_case.md`.

**V-302 is carried open.** It has a load and no orifice, deliberately. A two-phase PSV cannot be sized
on the API 520 gas equation — at 37.41 bara and a 0.748 vapour fraction the gas form is not the flow
regime, and `process.blocked_outlet_relief` publishes a two-phase isentropic exponent (260 574) where a
gas kappa belongs. The alternatives are an omega-method (Leung) sizing, for which azoth has no
provenance-traceable id, or a knockout drum ahead of the PSV that would make the gas case valid by
changing the relief stream. Until one is chosen and reviewed, the train's worst credible event has no
credited device. That is finding 3 of §1 and HAZ-54 of the HAZOP.

## 7. Cost and schedule

Class-4 (AACE) screening, 2025 USD, location factor 1.15: purchased equipment 15.8 MUSD, bare module
79.6 MUSD, **total installed CAPEX 384.80 MUSD** (−30/+50 % band 269–577), annual OPEX **40.13 MUSD/y**,
**4 957 USD/t H₂** and 492 USD/t CO₂ captured. The reformer is priced as a reactor, not a fired
furnace, so the CAPEX is a floor. The CAPEX is re-priced at 111.30 MW from the 100 MW equipment set (six-tenths on the gas rate, A37); the fuel side of the
111.30 MW basis is 11.3 % larger and a six-tenths re-scale gives about 385 MUSD, inside the class-4
band. OPEX carries the gas at 19.23 MUSD/y, electricity 3.53, amine make-up 0.73 and transport and
storage 2.42, plus the HAZOP scope. Schedule: 53 weeks, 31 activities, critical path through the
reformer convection bank, fed by the reformer tubes/catalyst and the CO₂ compressor; the PSA is
long-lead but not critical ([report/schedule.md](schedule.md)).

**ATR + ASU screen.** Autothermal reforming at 1273 K, S/C 2.0, O₂/C 0.45 gives 0.80 GJ H₂ per GJ NG
and needs **83.3 MW per 2 t/h** against the SMR's 111.3 MW — a 25 % gas advantage, not the 20 % the
frozen basis implied, because the SMR's fired duty now includes the full amine reboiler coil. It also
gives a 4.89 bar CO₂ partial pressure instead of 3.51 and no flue-gas amine, but it needs a 50 MUSD
ASU, 1.38 MW of ASU power and oxygen cleaning. Net CAPEX is +4.75 MUSD, neutral inside a class-4 band.
**SMR remains the base case** on the frozen concept; ATR should be re-screened with vendor data before
it displaces it, and the 25 % gas gap makes that re-screen more urgent than the frozen basis stated.

## 8. Risks and open items

| ID | Risk / open item | Effect | Owner |
|---|---|---|---|
| R1 | Basis moved to 111.30 MW (O-1) | the 100 MW nameplate holds 1.795 t/h, not 2.0 | planner |
| R2 | Electric load charged 1:1 as gas (O-2) | root 108.2–111.3 MW on the convention alone | process |
| R3 | Convection section 2.98 MW short of the LP coil (O-3) | auxiliary boiler needed; not in the energy balance | process |
| R4 | Flue amine at 10.39 t/h and 9.41 kPa pCO₂ (O-6) | 3.5–4.0 GJ/t is the realistic duty; root 121.5 MW | process |
| R5 | Two-phase relief on T-101 (O-5) | no PSV orifice; omega method or knockout drum | safety |
| R6 | CO₂ spec: 50 ppmv H₂O fails a 30 ppmv store spec | export spec negotiation | pvt |
| R7 | Injectivity at 100 m depth fails the fracture gradient | needs a 1 km+ store | pvt |
| R8 | PSA recovery 90 % and 99.97 % purity are vendor numbers | ±2 points moves product ±0.04 t/h | process |
| R9 | Scope 2: 3.7 MW at 0.2 kg/kWh ≈ 0.7 t/h CO₂ | the "blue" claim needs low-carbon power | planner |
| R10 | H₂ embrittlement, permeation, detonation unmodelled | material test + CFD | safety |
| R11 | Reformer tube life and CAPEX (priced as reactor) | CAPEX floor | field |

## 9. Evidence index

| Claim | Value | Unit | Calc id / source | Artefact |
|---|---|---|---|---|
| Total natural gas | 111.30 | MW LHV | derived: root of demand = budget | model/basis_solve.json |
| Total natural gas | 8.24 | t/h | derived: 111.30 × 3.6 / 48.6 | model/basis_solve.json |
| Reformer outlet | 540.0833 | mol/s | process.gibbs_reactor | model/basis_solve.json |
| H₂ product | 2.000 | t/h | process.gibbs_reactor + PSA 90 % | model/basis_solve.json |
| Syngas CO₂ | 12.028 | t/h | process.gibbs_reactor + eos.pt_flash | model/basis_solve.json |
| Flue CO₂ | 10.385 | t/h | carbon balance on the same runs | model/basis_solve.json |
| CO₂ produced / captured / emitted | 22.413 / 20.172 / 2.241 | t/h | 90 % on the produced total | model/basis_solve.json |
| Flue pCO₂ | 9.41 | kPa dry | combustion stoichiometry (100 MW basis) | model/hmb_results.json |
| E-103 / E-101 duty | 4.024 / 5.700 | MW | process.heater | model/basis_solve.json |
| Fired duty | 55.195 | MW | island balance, η 0.90 | model/basis_solve.json |
| Amine reboilers | 18.678 | MW | 3.0 GJ/t on 22.413 t/h | model/basis_solve.json |
| H₂ compression | 0.882 | MW | eos.gerg2008_ps_flash + ph_flash | model/core_h2_results.json |
| H₂ Z / density | 1.0408 / 5.28 | – / kg m⁻³ | eos.gerg2008_eos_phase | model/core_h2_results.json |
| CO₂ compression | 1.794 | MW | process.compressor ×4, scaled to 22.4 t/h | model/equipment_results.json |
| CO₂ density | 806.4 | kg m⁻³ | eos.co2_srk_density | model/pvt_results.json |
| Wellhead pressure | 108.674 | bara | darcy_weisbach | model/pvt_results.json |
| Governing relief | 6.681 | kg/s | process.blocked_outlet_relief | model/relief_results.json |
| Header sum | 7.237 | kg/s | process.relief_disposal_network | model/relief_results.json |
| LFL distance (screening) | 31.86 | m | process.gas_dispersion | model/consequence_results.json |
| Jet fire 4.73 kW/m² (screening) | 5.40 | m | process.jet_fire | model/consequence_results.json |
| Installed CAPEX | 384.80 | MUSD | process.topsides_facility_cost + HAZOP delta | model/field_results.json |
| OPEX | 40.13 | MUSD/y | assembled from field_results + the re-based gas line | model/basis_solve.json |

Every azoth number carries `calc_id`, `verification`, `skipped_checks`, `warnings`, inputs with units
and the script in the JSON. Verification status is `partially_verified` throughout: these are screening
numbers, not design deliverables.

## 10. Conclusion

The concept is feasible at **2.0 t/h and 90 % capture on 111.30 MW of natural gas**, with a zero energy
margin at 3.0 GJ/t and 59.9 % LHV efficiency, provided the flue-gas amine is sized for 10.39 t/h, the
convection section's 2.98 MW shortfall is resolved, and the two-phase relief case is closed. It is a
111.30 MW gas plant, not a 100 MW one; at 100 MW the same model holds 1.795 t/h. The HAZOP was run on
the 100 MW basis and the nodes it touched must be re-examined at the solved rate (see
[hazop/report.md](../hazop/report.md) §14 and [`CLOSEOUT.md`](../CLOSEOUT.md)).
