# AZ-FEED-09 — utility summary

Rev B · 9 December 2026 · screening/FEED · node 9 of the HAZOP

Every row is read from `model/equipment_results.json` (`utilities`, `claims`, `energy_verdict`)
and `model/hmb_results.json` (`amine_duty`). No value is re-derived here; the JSON path is the
trace. The workbook's **Utilities** sheet carries the same rows with the same paths.

## 1. Demand

| Utility | Condition | Demand | Basis | JSON path |
|---|---|---|---|---|
| Process steam | 25 bara, saturated, S/C 3.0 | 18.55 t/h | hand basis, equals the E-101 output | `equipment_results.json / utilities.reaction_steam_t_per_h` |
| BFW to E-101 | 105 °C, 25 bara | 18.92 t/h | hand basis, A-12 enthalpy balance | `equipment_results.json / utilities.bfw_t_per_h` |
| LP steam to the amine reboilers | 10 bara saturated, 2.14 GJ/t latent | 28.23 t/h | derived: 16.781 MW ÷ 2.14 GJ/t | `hmb_results.json / amine_duty.steam_t_per_h` |
| LP steam, second reading on record | 10 bara | 28.8 t/h | hand basis (2.10 GJ/t implied) | `equipment_results.json / utilities.amine_reboiler_lp_steam_t_per_h` |
| Cooling water | 5–15 °C supply, 10 °C rise | 1010 m³/h | hand basis, A-19 | `equipment_results.json / utilities.cooling_water_m3_per_h` |
| Cooling-water duty | — | 11.75 MW | sum of E-102, CO₂ intercoolers, E-204 | `equipment_results.json / utilities.cooling_water_mw` |
| Instrument air | 7 barg, dry | 300 Nm³/h | ASSUMPTION A-19 | `equipment_results.json / utilities.instrument_air_nm3_per_h` |
| Electric power | 11 kV, 50 Hz | 3.398 MW | by user, see §3 | `equipment_results.json / utilities.electric_mw_by_user.total` |

## 2. The steam balance does not close on E-101 alone

E-101 raises 18.5 t/h of 25 bara steam and the reaction consumes 18.55 t/h at S/C 3.0. The
waste-heat boiler is therefore fully consumed by the reformer feed and cannot also supply the
28.2 t/h of LP steam the two amine reboilers need (`energy_verdict.steam_note`, verbatim).

Consequence for the HAZOP, node 9: the LP reboiler steam must come from the flue-gas convection
section or a fired auxiliary boiler, and that heat comes out of the same 48.29 MW gross budget
that is already 5.5 MW short before compression (`energy_verdict.headline`). A loss of LP steam
is a loss of CO₂ capture on both absorbers, not a loss of H₂ production — that is the node 9
deviation to carry into the worksheet.

The 2 % discrepancy between 28.23 and 28.8 t/h is an implied latent heat of 2.14 vs 2.10 GJ/t.
Both readings are listed above; **the workbook does not pick one silently**. The derived value
(28.23 t/h) is the one consistent with the 16.781 MW reboiler duty and the 2.14 GJ/t VENDOR
latent heat.

## 3. Electric power by user

| User | Power (MW) | Note |
|---|---|---|
| K-201…K-204 CO₂ train | 1.611 | `process.compressor` ×4, PR cubic |
| K-101 H₂ compressor | 0.870 | notebook 09 §8, GERG-2008-H2 |
| P-101 A/B amine circulation | 0.167 | `hydraulics.pump_power`, 2 × 100 % |
| P-201 CO₂ pump | 0.000 | not required, the 4-stage train reaches 111 bara |
| Air coolers, BFW pump, balance of plant | 0.750 | ASSUMPTION |
| **Total** | **3.398** | `utilities.electric_mw_by_user.total` |

Scope 2: 3.398 MW at 8 000 h/y and 0.2 kg CO₂/kWh is about 0.68 t/h CO₂ — 34 % of the 2.01 t/h
stack emission again, so the "blue" claim depends on a low-carbon power contract (report risk R8).

## 4. Cooling water

11.75 MW at a 10 °C rise gives 1010 m³/h. The 10 °C rise is ASSUMPTION A-19; the site allows
5–15 °C, so at a 5 °C rise the flow doubles to about 2020 m³/h and the circulating-water pumps,
not the exchangers, become the constraint. The cooling-water return temperature is also the
CO₂ intercooler limit: stages 1–3 are intercooled to 40 °C, which needs a supply below about
30 °C — inside the 5–15 °C site envelope.

## 5. What this summary is not

It is not a utility P&ID, a hydraulic balance or a steam-header design. There is no let-down
station, no deaerator sizing, no condensate-polishing train and no instrument-air dryer sizing.
azoth has no utility-network model; every row above is a hand basis or a vendor value, and the
`calc_id` column in the workbook reads `(none)` where that is so.
