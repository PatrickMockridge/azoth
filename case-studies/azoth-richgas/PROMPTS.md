# AZ-RICHGAS — session prompts

The brief was set by **Even Solbraa** ([@EvenSol](https://github.com/EvenSol)), the NeqSim lead
developer, as a benchmark challenge: an example of the known upper limit of AI on a
process-engineering problem. It was given to one DeepSeek Harness session; this file reproduces
the prompts from that session, with line-wrap joins fixed and the wording unchanged.

The session had three user turns: the original brief below, the follow-up review prompt, and
`proceed`.

## Original brief

Use Azoth to develop and execute a screening-level dynamic study of depressurisation and restart
of a rich-gas pipeline. The purpose is to investigate retrograde condensation when the pressure is
reduced below the hydrocarbon cricondenbar, followed by revaporisation of the accumulated
hydrocarbon liquid during controlled restart and repressurisation.

Do not provide only a conceptual explanation. Build and run the calculations with Azoth. Clearly
distinguish calculated values, engineering assumptions and missing information.

### Fluid definition

Use the following process-adjusted rich-gas composition on a mole-percent basis:

| Component | mol% |
|---|---:|
| nitrogen | 0.21 |
| CO2 | 7.98 |
| methane | 79.38 |
| ethane | 7.91 |
| propane | 2.82 |
| i-butane | 0.44 |
| n-butane | 0.53 |
| i-pentane | 0.28 |
| n-pentane | 0.20 |
| n-hexane | 0.11 |
| C7 pseudo-component | 0.09 |
| C8 pseudo-component | 0.05 |
| C9 pseudo-component | 0.01 |
| C10 pseudo-component | 0.00 |

Normalize the composition before use and report the normalization correction.

Characterize the heavy pseudo-components explicitly. If no measured properties are available, use
transparent screening assumptions approximating n-heptane, n-octane and n-nonane, and report their
molar masses, densities and critical-property method.

The expected cricondenbar is approximately 102 barg. Treat this as a validation target, not as a
value to force by arbitrary tuning.

### Thermodynamic model validation

Create the fluid with SRK as the base equation of state. Repeat the phase-envelope and equilibrium
checks with Peng–Robinson. If available in the installed Azoth version, also test UMR-PRU or
another supported advanced mixing-rule model suitable for rich-gas dew-point prediction. Calculate
and report: cricondenbar pressure and corresponding temperature; cricondentherm temperature and
corresponding pressure; critical point; pressure and temperature ranges of the retrograde two-phase
region; hydrocarbon dew point pressures at 0, 5, 10 and 15 °C; maximum equilibrium liquid fraction
obtained during isothermal depressurisation. Compare the calculated cricondenbar with the
approximately 102 barg reference. Flag differences exceeding 2 bar. Do not rely only on a
phase-envelope convenience function. Verify key points with direct TP flashes and phase-fraction
calculations.

### 3. Screening pipeline model

Represent Åsgard Transport as a one-dimensional segmented pipeline with the following preliminary
basis:

- Length: 707 km
- Initial pipeline pressure: 180 bara
- Initial uniform fluid temperature: 10 °C
- Receiving pressure before shutdown: 110 bara
- Nominal operating flow before shutdown: 70 MSm3/day
- Internal diameter: assume 0.90 m unless a documented value is available
- Internal roughness: assume 45 micrometres
- External seawater temperature: 5 °C
- Overall heat-transfer coefficient: assume 5 W/(m2 K)
- Initial number of segments: 50
- Elevation: initially flat; identify this as an important limitation
- Dry rich gas with no free water or MEG in the base case

Perform a mesh-sensitivity check using at least 25, 50 and 100 segments. Use a compressible
transient mass and energy balance with pressure-dependent density, enthalpy, phase split and
Joule–Thomson cooling from Azoth.

If Azoth does not have a directly usable transient pipeline-depressurisation class, construct a
finite-volume model around Azoth TP PH flashes. Do not silently replace the pipeline with a single
perfectly mixed vessel. A lumped-volume model may be run only as a separate comparison case.

### Operating sequence

Simulate the following sequence.

**Stage A: Initial equilibrium**

Establish the initial steady or packed condition at 180 bara and 10 °C. Confirm that the fluid is
single phase and above its calculated cricondenbar.

Report initial: total inventory; average density; line-pack mass; phase state; enthalpy and
internal energy; pressure and temperature profiles.

**Stage B: Shutdown and settling**

Stop upstream gas export and close the upstream boundary. Continue downstream delivery until the
pipeline reaches a uniform or near-uniform settle-out pressure of 130 bara.

Then isolate the downstream boundary and allow a 12-hour thermal settling period toward the 5 °C
seawater condition.

Track whether liquid forms during cooling before active depressurisation.

**Stage C: Controlled depressurisation**

Depressurise from the downstream end through a controllable restriction or prescribed mass-flow
boundary.

Use a base depressurisation rate designed to reduce the average pressure: from the settled
condition to 115 bara; then through the 105 to 100 bara cricondenbar region; then to 80 bara;
finally to 50 bara. Use at least three cases:

- Slow: approximately 1 bar/hour near the phase boundary.
- Base: approximately 5 bar/hour near the phase boundary.
- Fast: approximately 10 bar/hour near the phase boundary.

Reduce the time step automatically when a segment enters or leaves the two phase region.

For every segment and time step track: pressure; temperature; gas, hydrocarbon-liquid and aqueous
phase fractions; liquid holdup or equilibrium liquid volume; component compositions in gas and
liquid; fluid density; speed of sound, if available; Joule–Thomson coefficient; local hydrocarbon
dew-point margin; cumulative discharged mass and composition. Identify: the time and location of
first liquid formation; the maximum total liquid inventory; the pressure at maximum retrograde
liquid dropout; the coldest fluid temperature; the segment with the largest liquid inventory;
enrichment of C3+ components in the liquid; whether the liquid begins to evaporate again at lower
pressure before restart.

**Stage D: Hold below cricondenbar**

Hold the pipeline at 80 bara for 12 hours with no flow and heat transfer to 5 °C seawater.

Calculate redistribution toward equilibrium and report: liquid inventory at the start and end of
the hold; change in gas and liquid composition; whether additional cooling increases liquid
dropout; whether gravity segregation is omitted by the model.

**Stage E: Controlled restart and repressurisation**

Restart from the upstream end with the original rich-gas composition.

Use upstream supply conditions of: 200 bara; 15 °C. Hold the downstream boundary initially closed
or at minimum withdrawal until the upstream pressure reaches 110 bara. Then reopen downstream
withdrawal gradually.

Simulate three restart ramps to the nominal 70 MSm3/day flow: 6-hour ramp; 12-hour ramp; 24-hour
ramp. Continue each case until the entire pipeline has returned to a stable single hydrocarbon
phase or until 48 hours after restart.

Track: pressure front and temperature front; transient liquid inventory; local liquid holdup;
revaporisation rate; heavy-component enrichment of the restarted gas; composition and liquid
arrival at the receiving end; time when the last segment becomes single phase; minimum temperature
during restart; required upstream pressure; cumulative gas introduced; cumulative gas and liquid
delivered downstream. Specifically test whether heating, repressurisation and replacement with
fresh gas completely revaporise the condensed liquid. If liquid remains, identify where, how much
and why.

### Sensitivity cases

Run at least the following sensitivities: initial temperature: 5, 10 and 15 °C; final
depressurisation pressure: 50, 80 and 100 bara; hold time: 0, 12 and 48 hours; heat-transfer
coefficient: 2, 5 and 10 W/(m2 K); SRK versus PR and, if supported, UMR-PRU; base composition
versus a heavier case made by increasing the total C6+ fraction by 20% and renormalizing; base
composition versus a lighter case made by decreasing the total C6+ fraction by 20% and
renormalizing; 6-, 12- and 24-hour restart ramps. Rank the parameters affecting: maximum liquid
inventory; minimum temperature; time to complete revaporisation; peak C3+ concentration at the
receiving end.

### 6. Conservation and quality checks

For every simulation, calculate: overall and component mass-balance errors; overall energy-balance
error; sensitivity to time-step reduction; sensitivity to spatial segmentation; consistency
between envelope predictions and direct flashes; whether every reported pressure is absolute or
gauge.

Required acceptance criteria: overall mass-balance error below 0.1%; individual component balance
error below 0.5%; numerical liquid inventory change below 2% when the number of segments is
doubled; key event times changing by less than 5% when the maximum time step is halved. If these
criteria are not met, state that the case is not numerically converged.

### Required outputs

Produce: A concise engineering summary. A table of all assumptions and their impact. The
normalized composition and heavy-end characterization. Phase-envelope results for each equation of
state. A pressure–temperature phase diagram showing: the phase envelope; cricondenbar; initial
state; shutdown and depressurisation path; hold state; restart path. Time plots of: inlet,
midpoint and outlet pressure; inlet, midpoint and outlet temperature; total liquid inventory;
discharged mass flow; downstream C3+ concentration. Pressure-distance, temperature-distance and
liquid-inventory-distance profiles at important times. A table showing first condensation, maximum
dropout, start of revaporisation and complete revaporisation. Mass and energy balance tables. A
comparison of the slow, base and fast depressurisation cases. A comparison of the three restart
ramps. The complete executable Python Azoth model, including version information and all
assumptions. Save machine-readable time-series and profile results as CSV files.

### Interpretation

Answer these engineering questions explicitly: At which pressure, temperature and location does
hydrocarbon liquid first form? What is the maximum liquid inventory in tonnes and cubic metres?
Does continued depressurisation below the pressure of maximum dropout cause retrograde
revaporisation? During restart, is revaporisation controlled mainly by pressure, temperature,
fresh-gas composition or residence time? Does all liquid evaporate before normal flow is restored?
What restart ramp produces the lowest downstream liquid-arrival risk? Is there a temporary rich-gas
or liquid surge at the receiving terminal? How sensitive is the conclusion to SRK versus PR and
heavy-end characterization? Which missing pipeline data would most improve the result? Is this
model sufficient for screening only, or is an OLGA/LedaFlow transient multiphase model required?
Do not present the result as an operating procedure or design verification. Treat it as a
thermodynamic and transient screening study requiring validation against the actual pipeline
geometry, thermal data, operating history, fluid analysis and Gassco operational constraints.

## Follow-up prompt — FIX IN THIS ORDER

This was the review-driven correction prompt, supplied after the first pass:

> FIX IN THIS ORDER
>
> 1. Make the declared characterization the base case.
>    `rows()` at `richgas_study.py:91` sets `pseudo_component=False` and omits properties;
>    `PSEUDO` (`:81`) is never passed. Build the full TBP card from
>    `tbp_fraction_component(q(M, "kg/mol"), q(density, "kg/m**3"))`, set
>    `pseudo_component=True`, and pass molar_mass, density, critical_temperature,
>    critical_pressure, acentric_factor, critical_volume, racket_z, parachor,
>    critical_viscosity, triple_point_temperature, heat_of_fusion,
>    ideal_gas_enthalpy_of_formation and cp_a..cp_d as quantities.
>    Keep the databank n-alkane run as a named sensitivity. State the card on every row of
>    every table and in every conclusion.
>
>    Verified checks for the TBP base (reproduce, then refine):
>      SRK cricondenbar ~104.15 bara at 266 K; PR ~100.98 bara at 264 K.
>      Dew at 10 °C: SRK 97.76 bara; PR 91.81 bara.
>      CVD max relative liquid: SRK 0.00250, PR 0.00207 at 60 bar; both turn over by 50 bar.
>    Databank sensitivity gives 99.86/96.87 bara and dew 90.91/84.54.
>    Target 103.013 bara (102 barg): TBP-SRK +1.14 bar (inside ±2); TBP-PR −2.03 (edge).
>    The report's “both EOS miss” is a property of the card it says it is not using.
>
> 2. Add the missing required sensitivities.
>    - C6+ ×0.8 / 1.0 / 1.2 (renormalised) for both cards. Reference scans:
>      databank SRK 96.86/99.86/102.63; PR 94.12/96.87/99.44.
>      TBP SRK 100.83/104.15/107.18; PR 97.83/100.98/103.84.
>    - UMR-PRU dew at 0/5/10/15 °C via `umr_pru_flash` (10 °C ≈87.8 bara), plus a coarse
>      retrograde grid if cheap. Note that `umr_pru_flash` takes databank names, so it cannot
>      use the TBP pseudo cards; state that limitation.
>
> 3. Keep the transient as a failed attempt, but correct the diagnosis.
>    - Every step is 300 s; for 50 cells, dx = 14.14 km; sound speeds 451/384/343 m/s at
>      180/130/80 bar give an acoustic CFL of 31–41 s (7–10× the step).
>    - The P–T table is clipped to 40–200 bar and 270–312 K; `invert` clamps to those bounds.
>      The failed run sits at exactly 200 bar and 270 K (−3.15 °C).
>    - The table is fixed-feed with no component tracking; only total mass error (1.47%) is
>      computed; there is no component or energy balance.
>    - `run_case` forces PR on a false premise: `molar_enthalpy_entropy` works for SRK
>      (−4277.3 vs PR −4358.4 J/mol).
>    Do not present event times as results. Keep `base_pr_50.csv` and
>    `transient_summary.json` as failure evidence. Do not rebuild the transient unless I ask.
>
> 4. Correct the report.
>    - Base = TBP card; databank card = sensitivity; card stated per row.
>    - In the databank sensitivity, PR first liquid is ~84.5 bara, not 80 (85 bara is single,
>      80 bara is two phase). In the TBP base, first liquid is ~97.8 (SRK) / 91.8 (PR).
>    - SRK cricondentherm “grid endpoint” is 330 K; 300 K is the last finite point.
>    - `normalization_factor` in `phase_study.json` is 0.009999 (percent→fraction), not
>      0.99990001. Rename or document it.
>    - `eos.transient_pipe` is isothermal (correct), but it does return `mass_inventory` and
>      `liquid_holdup_profile`; “no liquid-inventory output” is imprecise.
>    - Quantify the 70 MSm3/d / 0.9 m / 70 bar-drop inconsistency (rough friction gives
>      ~20 MPa over 707 km, not 7 MPa).
>    - Include the lower dew/bubble branch from the PR envelope and state that the exact
>      critical point did not converge.
>
> 5. Add the figures and README.
>    - P–T diagram from the envelope data with the operating path (180/10 initial, 130
>      settle, 80/50 blowdown, 200/15 restart).
>    - CVD liquid-volume plot.
>    - No transient time plots — the model did not converge.
>    - Root `README.md` in the style of `case-studies/azoth-feed-08/README.md`: status
>      (partial), corrected headline, deliverables, reproduce commands, and production
>      provenance (one DSH session, ~35 min, ~57.3M tokens, deepseek-flash v4.1 1017, the
>      brief prompt).
>
> RUN AND VERIFY
> - Rerun `--mode phase` and regenerate `data/*.json` and `data/*.csv` from the run; do not
>   hand-edit results.
> - No target tuning: the TBP card is the declared characterization, not a fit to 102 barg.
> - Do not fabricate transient or restart numbers.
> - Run one heavy command at a time; use `tools/gated.sh` for heavy commands.
> - At the end, give me a short change summary: what changed, which numbers moved, what is
>   still unanswered and why. Do not commit.

## Subsequent turn

`proceed`
