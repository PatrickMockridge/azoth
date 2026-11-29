# Rich-gas pipeline depressurisation and restart — screening study

**Status: partial.** The phase study is complete and regenerated from the
corrected run. The declared **Pedersen TBP card is the base fluid**; the databank
n-alkane card is a named sensitivity. The transient model failed its conservation
check and its event times are **not** reported. This is a thermodynamic and
numerical screening study, not an operating procedure or design verification.

## 1. Fluid definition and cards

The declared 14 rows sum to **100.01 mol%**. The zero C10 row is dropped and the
13 active rows are normalised. The normalisation multiplier is
**100/100.01 = 0.99990001**; the correction is **−0.01 mol% absolute**
(−1.0 × 10⁻⁴ relative). The earlier JSON field `normalization_factor = 0.009999`
was **percent-to-fraction (1/100.01)**, not this multiplier; the regenerated JSON
now states `percent_to_fraction = 0.01` and `normalization_multiplier =
0.99990001` explicitly.

| Component | Declared mol% | Normalized mole fraction |
|---|---:|---:|
| nitrogen | 0.21 | 0.00209979 |
| CO2 | 7.98 | 0.07979202 |
| methane | 79.38 | 0.79372063 |
| ethane | 7.91 | 0.07909209 |
| propane | 2.82 | 0.02819718 |
| i-butane | 0.44 | 0.00439956 |
| n-butane | 0.53 | 0.00529947 |
| i-pentane | 0.28 | 0.00279972 |
| n-pentane | 0.20 | 0.00199980 |
| n-hexane | 0.11 | 0.00109989 |
| C7 pseudo | 0.09 | 0.00089991 |
| C8 pseudo | 0.05 | 0.00049995 |
| C9 pseudo | 0.01 | 0.00009999 |
| C10 | 0.00 | dropped |

### Declared TBP card (base)

Built by `characterization.tbp_fraction_component(q(M, "kg/mol"),
q(density, "kg/m**3"))`; the C7/C8/C9 rows are marked `pseudo_component=True`
and carry the full card. The card is **not** a fit to 102 barg.

| Pseudo | MW kg/mol | density kg/m³ | Tc K | Pc bar | ω | Cv m³/mol | Racket Z | Parachor | μc Pa·s | Ttrip K | ΔHfus J/mol | ΔHf° J/mol |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| C7 | 0.100205 | 690 | 533.84 | 26.81 | 0.4798 | 4.072e-4 | 0.2636 | 293.78 | 2.502e-5 | 175.82 | 10,518 | −194,126 |
| C8 | 0.114232 | 708 | 556.45 | 23.80 | 0.5202 | 4.686e-4 | 0.2557 | 326.60 | 2.451e-5 | 200.90 | 13,702 | −214,642 |
| C9 | 0.128258 | 722 | 576.60 | 21.51 | 0.5599 | 5.238e-4 | 0.2504 | 359.42 | 2.413e-5 | 220.58 | 16,891 | −235,156 |

The CP coefficients are `cp_a`/`cp_b`/`cp_c`/`cp_d` = 9.1743/0.58964/−2.2642e-4/1e-10
(C7), 9.6267/0.67084/−2.5805e-4/1e-10 (C8), 10.6479/0.75278/−2.8974e-4/1e-10 (C9),
in J/(mol·Kⁿ). The full card is in `data/phase_study.json` under `cards`.

### Databank n-alkane card (named sensitivity)

The same components named n-heptane/n-octane/n-nonane, `pseudo_component=False`,
using the databank critical constants. This is the sensitivity, not the base.
Its n-heptane card (Tc 540.2 K, ω 0.3495) differs materially from the declared
TBP card (533.8 K, 0.4798).

## 2. Phase envelope — TBP card (base)

All pressures are **absolute (bara)**; `barg = bara − 1.01325`. The saturation
curves are `pvt.saturation_test` on a 2 K grid, with the upper-saturation maximum
refined by ternary search. **Card: TBP.** No target tuning.

| Quantity | SRK (TBP) | PR (TBP) |
|---|---:|---:|
| **Cricondenbar** | **104.158 bara at 266.48 K** | **100.981 bara at 263.47 K** |
| Cricondenbar, barg | 103.144 | 99.968 |
| Cricondentherm, last finite | 306 K (grid to 330 K) | 302 K (grid to 330 K) |
| Dew at 0 °C | 103.191 bara | 98.880 bara |
| Dew at 5 °C | 101.117 bara | 96.027 bara |
| Dew at 10 °C | **97.755 bara** | **91.807 bara** |
| Dew at 15 °C | 92.911 bara | 85.987 bara |

**Target check (T1 = 103.01325 bara = 102 barg).** TBP-SRK is **+1.144 bara
(+1.144 barg)**, inside the ±2 bar band. TBP-PR is **−2.032 bara (−2.032 barg)**,
just outside the band by 0.032 bara — the edge case. No parameter was tuned to
the target; the TBP card is the declared characterization.

The exact mixture critical point is **not reported**. `eos.critical_point` did
not converge after 60 iterations (residual 2.24 × 10⁴ against 1 × 10⁻⁹), and the
PR envelope's grid fallback declares a null critical point. That is a numerical
limit for this 13-component fluid, not a value to invent.

## 3. Databank n-alkane sensitivity

**Card: databank.** Same method, same grids.

| Quantity | SRK (databank) | PR (databank) |
|---|---:|---:|
| **Cricondenbar** | **99.856 bara at 264.06 K** | **96.889 bara at 261.01 K** |
| Cricondenbar, barg | 98.842 | 95.876 |
| Cricondentherm, last finite | 300 K (grid to 330 K) | 298 K (grid to 330 K) |
| Dew at 0 °C | 97.973 bara | 93.434 bara |
| Dew at 5 °C | 95.176 bara | 89.779 bara |
| Dew at 10 °C | 90.906 bara | 84.538 bara |
| Dew at 15 °C | 84.838 bara | 77.283 bara |

The databank card is 4.30 bar (SRK) and 4.09 bar (PR) below the declared TBP
card at the cricondenbar. The earlier report's “both EOS miss” was a property of
this sensitivity card, not of the declared characterization.

## 4. C6+ sensitivity — ×0.8 / ×1.0 / ×1.2

The C6+ fraction is n-hexane + C7 + C8 + C9, scaled by the factor and the whole
13-component composition renormalised. Cricondenbar, bara:

| Card | EOS | ×0.8 | ×1.0 | ×1.2 |
|---|---|---:|---:|---:|
| TBP | SRK | 100.827 | **104.158** | 107.181 |
| TBP | PR | 97.840 | **100.981** | 103.843 |
| databank | SRK | 96.865 | **99.856** | 102.628 |
| databank | PR | 94.126 | **96.889** | 99.463 |

The ×1.0 column is the base (TBP) or sensitivity (databank); it is not a separate
fit. The TBP-PR ×1.2 case reaches 103.843 bara, above the 103.013 bara target,
while TBP-PR ×1.0 is 2.03 bar below it. The heavy-end fraction therefore moves
the cricondenbar by about ±3.2 bar per ±20% C6+ for the TBP card.

## 5. UMR-PRU dew check

`eos.umr_pru_flash` on the databank names (the rule cannot take the TBP
pseudo-component rows). Dew pressure, bara:

| 0 °C | 5 °C | 10 °C | 15 °C |
|---:|---:|---:|---:|
| 96.861 | 93.139 | **87.810** | 80.468 |

A coarse retrograde grid (250–300 K, 80–115 bara) is in the JSON. **Limitation:**
this is a databank-card sensitivity only; it is not the declared TBP card.

## 6. Equilibrium liquid dropout at 10 °C (CVD)

`pvt.constant_volume_depletion`, 5-bar schedule. The relative volume is liquid
volume / saturation volume; it is a thermodynamic quantity, **not** a settled
line holdup.

### TBP card (base)

| Pressure bara | SRK relative liquid | PR relative liquid |
|---:|---:|---:|
| 180–100 | 0 | 0 |
| 95 | 0.000464 | 0 |
| 90 | 0.001154 | 0.000264 |
| 85 | 0.001664 | 0.000879 |
| 80 | 0.002026 | 0.001330 |
| 70 | 0.002427 | 0.001880 |
| 60 | **0.002500** | **0.002068** |
| 50 | 0.002367 | 0.002024 |

First equilibrium liquid is at the **calculated dew pressure**: 97.755 bara
(SRK) and 91.807 bara (PR). The 5-bar schedule first samples two-phase at 95 and
90 bara respectively. Both curves reach a maximum at 60 bara and turn over by
50 bara — retrograde revaporisation.

### Databank card (sensitivity)

| Pressure bara | SRK relative liquid | PR relative liquid |
|---:|---:|---:|
| 90 | 0.000119 | 0 |
| 85 | 0.000702 | 0 (single phase) |
| 80 | 0.001144 | 0.000460 |
| 70 | 0.001693 | 0.001148 |
| 60 | 0.001877 | 0.001447 |
| 50 | 0.001826 | **0.001485** |

First equilibrium liquid is at 90.906 bara (SRK) and **84.538 bara (PR)**; the
85 bara PR sample is single phase and 80 bara is two-phase. The earlier “80 bara
first liquid” was the first scheduled two-phase point, not the dew pressure.
The databank SRK curve also turns over between 60 and 50 bara; the PR curve is
still rising at 50 bara.

## 7. PR envelope lower branch and critical point

The PR envelope trace is **databank-card only**. The dew branch gives
cricondenbar 96.887 bara at 260.73 K and cricondentherm 298.75 K at 41.58 bara.
The lower (bubble) branch is the grid fallback's: it sits at the 1 bar grid floor
over most of the range and rises to about 31.4 bar by 298 K. It is plotted in
`figures/phase_diagram.png` as a dotted line, but it is **not** a validated bubble
curve. The exact critical point did not converge and is omitted. The TBP-card
dew curve is the saturation grid; its lower branch is not traced.

## 8. Transient model — failed attempt (not a result)

The brief's Stage A–E transient was attempted as a segmented finite-volume model
around azoth flashes. It did **not** converge. No first-liquid time, maximum line
inventory, temperature front, restart revaporisation time or ramp ranking is
reported.

Corrected diagnosis:

* **Acoustic CFL.** Every step was 300 s. With 50 cells, dx = 14.14 km; sound
  speeds 451/384/343 m/s at 180/130/80 bar give an acoustic CFL of **31–41 s**
  (7–10× the step). The explicit march was not resolving the acoustic mode.
* **Table clipping.** The P–T property table covered **40–200 bara and
  270–312 K**; `invert` clamped to those bounds. The failed run sits exactly at
  the 200 bara / 270 K (−3.15 °C) corner.
* **Fixed feed.** The table had no component tracking. Only **total mass** error
  was computed (1.47%); there was no component or energy balance.
* **False PR force.** `run_case` forced PR on the false premise that
  `molar_enthalpy_entropy` was PR-only. It returns SRK **−4277.3 J/mol** against
  PR **−4358.4 J/mol** at 180 bara/10 °C. The false premise is dropped, but
  `Params.eos` still defaults to `"pr"` so the retained evidence reproduces. The
  evidence is the **databank-card PR** run, not the TBP card.

Failure evidence: `data/base_pr_50.csv` (checkerboard cell pressures, 1.47% mass
error) and `data/transient_summary.json`. Do not use their event times.

For the record, `eos.transient_pipe` **is** isothermal, but it does return
`mass_inventory` and `liquid_holdup_profile`; the earlier “no liquid-inventory
output” was imprecise. It still cannot provide the energy balance, temperature,
Joule–Thomson cooling or restart composition this brief asks for.

## 9. 70 MSm³/d / 0.90 m / 70 bar-drop inconsistency

A rough check with `eos.pipe_beggs_and_brills` (SRK, 707 km, 0.90 m, 45 µm,
70 MSm³/d ≈ 34,265 mol/s at 15 °C; the screen used 34,286 mol/s, a 0.06%
difference below the quoted precision, 283.15 K, 10 increments) gives the table
below. The 400 bara inlet is used only to keep the outlet positive; at 180 bara
the same flow over-draws the line.

| Inlet bara | Outlet bara | Total drop | Superficial velocity |
|---:|---:|---:|---:|
| 400 | 232.7 | **16.73 MPa** | 3.2 → 4.1 m/s |

The drop is about **16.7 MPa**, the same order as the rough 20 MPa estimate and
not the 7 MPa implied by 180 → 110 bara. At a 180 bara inlet the same flow would
leave far below 110 bara. The 0.90 m / 70 MSm³/d / 70 bar-drop basis is therefore
internally inconsistent; the actual ID, roughness or flow must differ. This is a
basis finding, not a transient result.

## 10. Assumptions and missing data

| Assumption | Value / basis | Impact | Card |
|---|---|---|---|
| Composition | 100.01 mol% normalised by 0.99990001 | −0.01 mol% | both |
| C7/C8/C9 | n-alkane MW/density + Pedersen TBP card | first-order on cricondenbar/dropout | TBP base |
| Base EOS | SRK and PR saturation grids | cricondenbar spread 3.18 bar | TBP |
| Critical point | not converged; omitted | retrograde region bounded by cricondentherm | TBP/databank |
| Line | 707 km, 0.90 m, 45 µm | pressure gradient and line pack | both |
| Elevation | flat | no hydrostatic head; important limitation | both |
| Heat transfer | U = 5 W/(m² K), sea 5 °C | temperature/dropout | both |
| Dry gas | no water/MEG; no hydrate/wax/asphaltene | hydrocarbon-only envelope | both |
| Transient | failed; no event times | Q2 time/location and Q3–Q5 unanswered | databank-card PR evidence |

Missing data that would most improve the result: measured C6+ analysis and
cricondenbar/CVD; as-built elevation, wall thickness, coating/insulation and
burial; actual ID and roughness; operating history; valve/restriction data; a
validated transient multiphase model.

## 11. Answers to the interpretation questions

* **Cricondenbar vs 102 barg.** TBP-SRK is +1.14 bara (inside ±2); TBP-PR is
  −2.03 bara (edge, just outside). The databank sensitivity is 4.1–4.3 bar lower.
  The exact critical point is unavailable.
* **First liquid / maximum dropout / revaporisation.** Thermodynamic part only:
  first liquid at 97.755 bara (TBP-SRK) or 91.807 bara (TBP-PR) at 10 °C; maximum
  relative dropout 0.00250 (SRK) or 0.00207 (PR) at 60 bara; both turn over by
  50 bara. Time, location and line inventory are **not** answered.
* **Restart revaporisation, ramp ranking, C3+ arrival.** **Not answered** — the
  transient did not converge. No ramp is recommended.
* **Is the model sufficient?** The phase/CVD part is screening-grade; the
  transient is not. OLGA/LedaFlow is required for the dynamic and compositional
  questions.

## 12. Files and reproduce

| File | What it is |
|---|---|
| `model/phase_study.py` | corrected phase study (TBP base + databank sensitivity) |
| `model/richgas_study.py` | driver; `--mode phase` regenerates the data |
| `data/phase_study.json` | all phase/CVD/C6+/UMR/envelope values |
| `data/phase_envelope.csv` | saturation curves, with card column |
| `data/cvd_liquid_volume.csv` | CVD points, with card column |
| `figures/phase_diagram.png` | P–T envelopes and operating path |
| `figures/cvd_liquid_volume.png` | CVD liquid-volume curves |
| `data/base_pr_50.csv`, `data/transient_summary.json` | failed transient evidence only |

Reproduce from the repository root:

```bash
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode phase
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode tbpcheck
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode sanitize
```

## 13. Verification status

All phase values come from azoth `pvt.saturation_test`,
`pvt.constant_volume_depletion`, `eos.pt_phase_envelope`, `eos.critical_point` and
`eos.umr_pru_flash`, marked `partially_verified` by azoth: screening values, not
design deliverables. The TBP base reproduces the verified checks (SRK 104.158,
PR 100.981, dew 97.755/91.807, CVD 0.00250/0.00207); the databank sensitivity
reproduces 99.856/96.889 and 90.906/84.538. The pressure-drop check is a
screening Beggs–Brill result. The transient is an external driver around azoth
kernels and is **not converged**.
