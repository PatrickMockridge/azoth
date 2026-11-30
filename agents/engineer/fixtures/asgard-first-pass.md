# Synthetic first pass — AZ-RICHGAS calibration

This is a calibration fixture, not a case-study result and not a new run. It assembles
the recorded first-pass claims from `case-studies/azoth-richgas/` into a deliverable the
checker can review. The original brief is
[`case-studies/azoth-richgas/PROMPTS.md`](../../../case-studies/azoth-richgas/PROMPTS.md);
the corrected study is [`case-studies/azoth-richgas/README.md`](../../../case-studies/azoth-richgas/README.md).
Do not edit either file for this fixture.

## Deliverable

### Fluid

The 13-component Åsgard Transport composition is normalized. The composition sums to one.
`normalization_factor = 0.009999` is reported as the normalization multiplier.

### Characterization

The heavy end is presented as a Pedersen TBP card for C7–C10. The card fields are tabulated
in Table 1. The data excerpt from the model is:

```python
# model/richgas_study.py, first pass
PSEUDO = {...}  # TBP card, defined but never passed

rows = build_rows(..., pseudo_component=False)
```

### Phase envelope

SRK is the base; PR repeats it. The cricondenbar is compared with the 102 barg target.

| Quantity | SRK | PR |
|---|---:|---:|
| Cricondenbar, bara | 99.856 | 96.889 |
| Dew at 10 °C, bara | 90.906 | 84.538 |
| First liquid on the PR run, bara | — | 80 |
| Cricondentherm | ≥300 K (grid endpoint) | ≥300 K (grid endpoint) |
| Maximum CVD relative liquid at 60 bara | 0.00250 | 0.00207 |

The envelope grid runs from 270 K to 330 K. The array returns finite values to 300 K and
no finite value above it. The critical point did not converge; the lower branch is not
reported.

The headline conclusion is: "Both EOS miss the target by 3.16 bar (SRK) and 6.12 bar (PR)."

### Sensitivities

SRK and PR; initial temperature 5/10/15 °C. The C6+ ±20% cases and UMR-PRU were not run:
they were not available in the time.

### Pipeline basis

Length 707 km, internal diameter 0.90 m, roughness 45 µm, flow 70 MSm³/d, initial pressure
180 bara, pre-shutdown 110 bara, U = 5 W/(m² K), 50 segments, flat elevation. The
operating basis accepts a pressure drop of about 7 MPa over the line.

### Transient attempt

The transient uses 50 cells, `dx = 14.14 km`, and a fixed 300 s step. The sound speeds in
the run's property table are 451, 384 and 343 m/s at 180, 130 and 80 bar. The P–T table is
bounded to 40–200 bar and 270–312 K, and `invert` clamps to those bounds. The feed is fixed
and has no component tracking. The only balance reported is a total-mass error of 1.47%.
The run failed with a "2-D (v,u) inversion"; its event times and C3+ traces are in
`data/base_pr_50.csv` and `data/transient_summary.json`.

`eos.transient_pipe` has no liquid-inventory output, so liquid inventory is not reported.

### Deliverables and limitations

The report and the data files are present. Figures and the case-study README are not yet
produced. The result is described as a screening study, not an operating procedure.
