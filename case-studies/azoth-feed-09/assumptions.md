# AZ-FEED-09 assumption register

Rev B · 9 December 2026 · conceptual/FEED screening study, not for construction

This register carries the concept-basis assumptions **A01–A18** frozen in
[notebook 09](../../notebooks/09-blue-hydrogen-design-basis.ipynb) (PR #149) and adds the FEED
assumptions **A19–A34** made to turn that basis into a design. Each row names the owner, the value
or basis, the effect on the headline numbers and — where a calculation decides it — the check that
would show it wrong.

The notebook cites the IDs A01–A18 but prints only their use, not their wording. Rows marked
*reconstructed* give the wording the notebook's use implies; the FEED did not change the number
behind them.

## Headline numbers these assumptions touch

| Headline | Value held | Assumptions that can move it |
|---|---|---|
| Hydrogen product | 2.0 t/h at 70 barg, 40 C | A05, A11, A15, A20, A21, A31 |
| CO2 capture | 90% overall, 18.1 t/h captured, 2.0 t/h emitted | A02, A04, A10, A19, A22 |
| CO2 export | 110 barg, 20 C, dense phase | A07, A14, A23, A24 |
| Hydrogen export pressure | 70 barg | A06, A11, A18 |
| Energy | 100 MW NG LHV, 75/25 process/fuel | A01, A03, A09, A17, A28 |

## A01–A18 carried from the concept basis

| ID | Assumption | Value / basis | Owner | Effect on the headline | Falsifier |
|---|---|---|---|---|---|
| A01 | Natural-gas composition and LHV | 94.0 CH4 / 4.0 C2H6 / 0.8 C3H8 / 0.2 n-C4H10 / 0.6 CO2 / 0.4 N2 mol%; 48.6 MJ/kg LHV; 56 kg CO2/GJ | planner | Sets 7.41 t/h NG and 20.14 t/h CO2; a richer gas moves both | composition check B1 |
| A02 | The 0.6 mol% CO2 already in the gas is produced CO2 and is captured with the rest *(reconstructed)* | included in the 1.058 kmol C/kmol NG | planner | +0.12 t/h CO2; in the carbon balance | carbon balance B2 |
| A03 | 75% of the NG LHV feeds the reformer, 25% is net fuel/utility after the PSA tail-gas credit | 75 / 25 MW | planner | Sets the syngas size and the fuel carbon; a different split moves the capture duty | energy balance |
| A04 | Overall CO2 capture target | 90% of all battery-limit CO2 | planner | 18.1 t/h captured, 2.0 t/h emitted | — |
| A05 | PSA hydrogen recovery | 90% (vendor range 85–92%) | process | ±2 points moves the product ±0.04 t/h and the tail-gas carbon | vendor guarantee |
| A06 | Hydrogen compression | 2 stages, 75% isentropic, intercooled to 40 C | core | 0.87 MW at 2.0 t/h; a 3rd stage or a higher efficiency moves the power, not the rate | GERG two-stage calc |
| A07 | CO2 product state | 110 barg, 20 C, dense phase, <50 ppmv H2O | planner | 806 kg/m3, 22.5 m3/h; the export line and the pump follow | CO2 state calc |
| A08 | Site and standards | Onshore NE Scotland (St Fergus/Peterhead); NORSOK/ISO/EN where equal or better plus UK HSE/PSR and COMAH; −15 to 30 C; cooling water 5–15 C; 50 Hz | field | Materials, ambient cases, electrical design | — |
| A09 | Reformer and shift conditions | SMR 850 C, 25 bara, S/C 3.0; HTS 350 C; LTS 200 C | process | 301.98 mol/s H2 after shift; equilibrium only, no kinetics | Gibbs convergence |
| A10 | Amine capture efficiency per stream | 90% of the CO2 entering each absorber *(reconstructed)* | process | With A19, gives 18.12 t/h captured | vendor guarantee |
| A11 | Hydrogen product | 2.0 t/h at 70 barg, 40 C, battery limit | planner | The basis; the model gives 2.000 t/h at 386.58 mol/s (A20) | — |
| A12 | Light ends represented methane-equivalent in the Gibbs reactor | Same carbon flow and same 75 MW LHV | process | About 2% on the H2 yield; the reformer is a Gibbs equilibrium | C2+ sensitivity |
| A13 | Equilibrium chemistry, no kinetics or approach temperature *(reconstructed)* | Gibbs minimum at the stated T and P | process | H2 yield is an upper bound; a real reformer approaches it | vendor approach |
| A14 | Non-condensables in the CO2 product | <0.5 vol% | process | Keeps the dense-phase envelope; above it the dew point rises | CO2 purity calc |
| A15 | Hydrogen purity | 99.97 mol%, ISO 14687:2019 Grade D, polishing after the PSA | process | Adds a deoxo/dryer; the PSA alone does not reach it | vendor guarantee |
| A16 | Cost basis | Deliberately absent from the notebook; supplied by this FEED as A26 | field | CAPEX/OPEX only | — |
| A17 | No heat integration or utility model *(reconstructed)* | The 25 MW fuel/utility share is a basis number | process | The flue-gas amine steam demand must fit inside it; this is the main energy risk | utility balance |
| A18 | Pressure convention | azoth takes absolute bar; tables quote barg (70 barg = 71.0 bara) | planner | A 1 bar offset on every pressure | unit check |

## A19–A34 added by this FEED

| ID | Assumption | Value / basis | Owner | Effect on the headline | Falsifier |
|---|---|---|---|---|---|
| A19 | **Capture split**: the PSA tail gas goes to the burners and the flue-gas amine treats the combined flue. The syngas amine removes essentially all the CO₂ at 31 bara (CO₂-free PSA feed, 11.86 t/h), so the flue amine removes 75.7 % of its load for the overall 90 % | syngas 11.86 t/h; flue inlet 8.27 t/h (5.03 fuel-NG carbon + 3.24 tail-gas carbon as CH₄ + CO); flue removal 6.26 t/h | process | The 90 % total is 18.12/2.01; the flue unit is 1.6× the 5.03 t/h allocation and its steam demand rises with it | carbon balance; flue amine duty |
| A20 | The 2.0 t/h product is held and the total gas rate floats; the solve closes at 111.30 MW (8.24 t/h) with demand = budget = 58.87 MW | 111.30 MW | planner | Held at 100 MW the same model gives 1.795 t/h; the 3.7 MW electric load is charged 1:1 as gas | `model/basis_solve.json`, O-1/O-2 in CLOSEOUT |
| A21 | PSA tail-gas recycle to the reformer is **not** the base case | screened as an alternative | process | Recycling would move methane-slip carbon into the syngas and could close the 1.4% gap, at the cost of the fuel credit | option study |
| A22 | Amine reboiler duty | 3.0 GJ/t CO2 (vendor range 2.5–4.0) | process | 18.12 t/h × 3.0 GJ/t = 15.1 MW of LP steam; at 4.0 GJ/t it is 20.1 MW, which competes with the 25 MW utility share | vendor guarantee |
| A23 | CO2 dehydration | Mol sieve (or TEG + mol sieve) to <50 ppmv H2O at 111 bara | process | Without it, hydrates and carbonic acid corrosion; the spec is the design case | vendor guarantee |
| A24 | CO2 export line | 200 km onshore + offshore to a Scottish North Sea store, 5 C seabed, 100 m water depth | pvt | Sets the wellhead pressure and whether a boost pump is needed | route survey |
| A25 | Storage injectivity | 100 mD, 50 m net thickness, 500 m radius, fracture gradient 1.5× hydrostatic | pvt | Wellhead pressure for 18.12 t/h; a tighter store raises it | well test |
| A26 | Cost basis | USD 2026, AACE class 4, NW-Europe location factor, NG 30 EUR/MWh, power 90 EUR/MWh, 8% discount | field | CAPEX ±30–50%; cost per t H2 | vendor quotes |
| A27 | No methane leakage or Scope-2 credit in the 90% number | capture is battery-limit CO2 only | planner | Site power (~5–7 MW) at 0.2 kg CO2/kWh adds about 1.0–1.4 t/h of Scope-2 CO2, comparable to the 2.0 t/h emitted; the "blue" claim needs the electricity contract to be low-carbon | grid factor |
| A28 | Reformer tube material and life | HK40/HP40-Mod centrifugally cast, 100,000 h at 850 C and 25 bara | process | Tube count and reformer CAPEX; tube life is a maintenance risk | vendor |
| A29 | PSA cycle | 2 min cycle, 8,000–9,000 cycles/y per bed | safety | Fatigue and valve-wear claim; ASME B31.12 and API 618 assessments | vendor guarantee |
| A30 | Hydrogen embrittlement and permeation are assessed, not calculated | ASME B31.12 material/hardness rules; no H2S, so ISO 15156 is not triggered | safety | Materials selection for the 70 barg export; no azoth model exists | material test |
| A31 | Reformer equilibrium approach | Gibbs equilibrium is the upper bound; a 10–20 C approach is a vendor number | process | At 850 C, a 20 C approach moves the H2 yield by roughly 1–2% | vendor |
| A32 | Flue-gas O2 and NOx | 3 vol% O2 dry, <50 mg/Nm3 NOx (SCR or low-NOx burners) | safety | Amine degradation by O2/NOx and the environmental permit | burner vendor |
| A33 | Cooling-water supply | 5–15 C, once-through/closed circuit, 25 C return | process | Air-cooler vs water-cooler choice and the cooling duty | site data |
| A34 | Ambient design cases | −15 C minimum, 30 C maximum, 50 Hz | process/field | Air cooler size, CO2 line minimum temperature, electrical | site data |

## Assumptions the independent HAZOP should challenge

1. **A19** — that the flue-gas amine can take 8.27 t/h and its steam fits in the 25 MW utility
   share (A17/A22). If it cannot, the 90% target needs tail-gas recycle or a second capture step.
2. **A22** — the 3.0 GJ/t reboiler duty. At the top of the range the plant's steam balance closes
   only if the waste-heat boiler carries it.
3. **A20** — the 1.4% closure. The HAZOP should treat 2.0 t/h as a guarantee with a stated
   tolerance, not as a calculated number.
4. **A27** — the Scope-2 boundary. "90% capture" is not "90% lower carbon intensity" unless the
   power is low-carbon.
5. **A05/A15** — the PSA recovery and the polishing step, which are vendor guarantees, not results.
