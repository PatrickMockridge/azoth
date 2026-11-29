# AZ-RICHGAS — Åsgard Transport depressurisation and restart

**Status: partial · corrected phase study · 29 November 2026 · screening study, not an operating procedure or design verification**

The brief was set by **Even Solbraa** ([@EvenSol](https://github.com/EvenSol)), the NeqSim lead
developer, as a benchmark challenge: an example of the known upper limit of AI on a
process-engineering problem.

This package is two things: a screening study of retrograde condensation and revaporisation in a
707 km rich-gas line, and a case study of one DeepSeek Harness (DSH) session on that brief — what
it produced, what it missed, what examining the output required, and how the application performed
on this work scope.

The phase and liquid-dropout screening is complete. The declared Pedersen TBP card is the **base
fluid**; the databank n-alkane card is a named **sensitivity**. The transient depressurisation and
restart model was built but did not converge, and its event times are not results. The exact
critical point did not converge and is omitted. The 70 MSm³/d / 0.90 m / 70 bar basis is
internally inconsistent.

## How this was produced

One DSH session on the rich-gas brief, in three user turns: the original brief, a review-driven
FIX prompt, and "proceed". The model was **deepseek-flash v4.1 1017**, the harness DSH 0.2.2-rc.5,
the preset `azoth-engineer`, and the workspace this repository worktree. The opening brief was:

> "Use Azoth to develop and execute a screening-level dynamic study of depressurisation and
> restart of a rich-gas pipeline … investigate retrograde condensation … followed by
> revaporisation … during controlled restart and repressurisation."

The full original brief and the follow-up FIX prompt are reproduced verbatim in
[`PROMPTS.md`](PROMPTS.md).

The opening pass is recorded at roughly **35 minutes and 57.3M tokens**; the session's wall clock
to the review was longer because of the long tool runs. It produced a coherent phase study, but it
used the databank n-alkane card as the base while the report presented the TBP card. The
review-driven correction pass took roughly **37 minutes**, rebuilt the full TBP card, added the C6+
and UMR-PRU checks, regenerated the phase data and figures, and corrected the report. The full
session ran **~119 minutes** and consumed **1.10M uncached input + 205k output + 95.3M cache-read
tokens (~96.6M including cache)**; the phase run alone took **1041.5 s**. The full
transcript is `SESSION.md` (2.1 MB, 19,806 lines), retained outside the repository; the performance
metrics are reproduced below.

## Corrected headline

| Quantity | TBP card (base) | Databank card (sensitivity) | Target |
|---|---:|---:|---:|
| SRK cricondenbar | **104.158 bara** at 266.48 K (103.144 barg) | 99.856 bara at 264.06 K | 103.013 bara (102 barg) |
| PR cricondenbar | **100.981 bara** at 263.47 K (99.968 barg) | 96.889 bara at 261.01 K | 103.013 bara |
| SRK dew at 10 °C | **97.755 bara** | 90.906 bara | — |
| PR dew at 10 °C | **91.807 bara** | 84.538 bara | — |
| SRK CVD max relative liquid | **0.00250 at 60 bara** | 0.00188 at 60 bara | — |
| PR CVD max relative liquid | **0.00207 at 60 bara** | 0.00149 at 50 bara | — |

TBP-SRK is **+1.14 bara** from the target (inside ±2 bar); TBP-PR is **−2.03 bara** (edge, 0.03
outside). The databank card is 4.1–4.3 bar lower and was the source of the first pass's "both EOS
miss" sentence. Both TBP CVD curves turn over by 50 bara — retrograde revaporisation. UMR-PRU dew
at 10 °C is 87.810 bara, but the rule takes databank names only and cannot use the TBP pseudo
cards. The PR envelope lower branch is databank-card only; the exact critical point did not
converge.

C6+ ×0.8/1.0/1.2 (renormalised) moves the TBP cricondenbar to SRK 100.827/104.158/107.181 and PR
97.840/100.981/103.843 bara; the databank card spans SRK 96.865/99.856/102.628 and PR
94.126/96.889/99.463 bara. The target is inside the card and EOS spread. No parameter was tuned to
it.

## Why this study was hard

### The heavy end controls the answer

C6+ is **0.26 mol%** of the feed (n-hexane 0.11 + C7 0.09 + C8 0.05 + C9 0.01). The two defensible
cards move the cricondenbar by 4.1–4.3 bar: TBP SRK 104.158 against databank 99.856, TBP PR
100.981 against 96.889. The 102 barg target sits inside that spread. A ±20% change in the C6+
fraction moves the TBP cricondenbar by about ±3.2 bar. The TBP card is the declared
characterization, not a fit; the databank card is the sensitivity that shows the uncertainty.

### Retrograde behaviour is small but decisive

At 10 °C the TBP dew is 97.755 bara (SRK) and 91.807 bara (PR). The CVD liquid volume peaks at
0.00250 / 0.00207 of the saturation volume at 60 bara, then falls by 50 bara. That is about 0.2% of
the cell volume, but it is the difference between a single-phase restart and a two-phase one. The
CVD number is a thermodynamic relative volume, not a settled line holdup.

### The transient is outside the kernel scope

The brief asks for a compressible mass and energy balance with pressure-dependent density,
enthalpy, phase split, Joule–Thomson cooling, component tracking, 25/50/100 cells and 6/12/24 h
restart ramps. `eos.transient_pipe` is isothermal, so the study built a segmented finite-volume
driver around azoth flashes. It failed: 300 s steps against a **31–41 s acoustic CFL** (dx = 14.14
km; sound speeds 451/384/343 m/s); a P–T table clipped to **40–200 bara and 270–312 K** (the failed
run sits at the 200 bara / 270 K corner); a fixed-feed table with no component tracking; total mass
error **1.47%**; and no component or energy balance. The event times and inventories in the
evidence CSV/JSON are artifacts of that failure, not results.

### The basis does not close

707 km, 0.90 m, 45 µm, 70 MSm³/d (≈34,265 mol/s at 15 °C), 180→110 bara. A Beggs–Brill screen gives
**16.73 MPa** over the line at a 400 bara inlet, not the ~7 MPa implied by the stated drop. The
actual ID, roughness or flow must differ. The phase screen is unaffected; the transient basis is
unresolved.

### The brief's acceptance gates are strict

Overall mass balance <0.1%, component <0.5%, liquid inventory <2% on doubled segments, event times
<5% on a halved step, and slow/base/fast blowdown plus 6/12/24 h restart ramps. The phase part meets
its gates; the transient part does not.

## Examining the output

The first pass was fluent, internally consistent and precise-looking. That was the problem. Its
error was **provenance, not arithmetic**: the report tabulated a Pedersen TBP card and disclosed in
a note that the phase runs used the databank card, but the headline did not carry that card.
`rows()` in `model/richgas_study.py` set `pseudo_component=False` and never passed `PSEUDO`; every
phase number was computed on the databank n-alkane card. The numbers reproduced exactly, and
reproduction did not validate them. The independent rerun with the declared card moved the
cricondenbar by 4.1–4.3 bar and flipped the verdict: "both EOS miss" was a property of the
sensitivity card, not the declared fluid.

| First pass | What the review found | Correction |
|---|---|---|
| TBP card presented; databank card computed | `pseudo_component=False`; `PSEUDO` never passed | TBP base, databank sensitivity |
| "Both EOS miss" by 3.16/6.12 bar | card artifact | TBP-SRK +1.14 (inside ±2); TBP-PR −2.03 (edge) |
| C6+ ±20% and UMR-PRU missing | both were in the brief | added; UMR at 10 °C 87.810 bara |
| Transient cause "2-D (v,u) inversion" | 300 s vs 31–41 s CFL; table clip; fixed feed; 1.47% mass | diagnosis corrected; not rebuilt |
| PR first liquid "80 bara" | dew is 84.538; 85 bara is single phase | corrected |
| Cricondentherm "≥300 K (grid endpoint)" | 330 K is the grid end; 300 K is the last finite point | corrected |
| `normalization_factor` 0.009999 | percent-to-fraction, not the 0.99990001 multiplier | renamed and documented |
| "No liquid inventory" from `transient_pipe` | it returns `mass_inventory` and `liquid_holdup_profile` | corrected |
| 70 MSm³/d basis accepted | Beggs–Brill gives 16.73 MPa, not 7 MPa | quantified |

The failed transient posed a second output problem: `data/base_pr_50.csv` (1,634 rows) and
`data/transient_summary.json` contain event times, inventories and C3+ traces that look like
results. The review checked the step count (every step 300 s), the CFL, the table bounds and the
balance scope; the run is a boundary artifact. The correction keeps the evidence and withdraws the
event times. It did not rebuild the transient.

The audit that made the package defensible:

1. Match every number to its card (TBP or databank).
2. Check dew against the first scheduled CVD sample, relative liquid volume against line holdup,
   bara against barg, and the normalization multiplier against percent-to-fraction.
3. Check convergence flags and omitted values (critical point, lower branch, UMR names-only).
4. Check the transient's CFL, table bounds, feed and balance scope.
5. Check code defaults against the prose (`Params.eos` still defaults to `"pr"`; 34,286 vs 34,265
   mol/s).

## How the DSH application performed

| Metric | Value |
|---|---|
| Session | 3 user turns (brief, FIX review, "proceed"), 231 steps, 294 tool calls, 27 error-flagged results, no LLM retries |
| Wall clock | ~119 min (20:11–22:10Z); correction tranche ~37 min; tool time ~48 min, LLM time ~24 min |
| Tokens | 1,101,253 uncached input + 205,123 output + 95,279,616 cache-read (~96.6M incl. cache); ~57.3M recorded for the opening pass |
| Context | 1M window; final surface ~514.5k, pressure ~585.7k; 58 prune events (337,712 tokens), 44 system re-injections |
| Phase run | 1041.5 s (~17.4 min) |
| Output | 43 KB phase JSON, 18 KB + 48 KB Python, 14 KB report, two figures, three CSVs, ~1 MB failed-transient evidence |

**Strengths.** The session ran real azoth calculations, not a conceptual essay: `pvt.saturation_test`,
`pvt.constant_volume_depletion`, `eos.pt_phase_envelope`, `eos.critical_point`, `eos.umr_pru_flash`
and `eos.pipe_beggs_and_brills`, plus a full 13-component TBP card and a real finite-volume attempt.
It was honest about the failed transient — it refused to present its event times as results and
retained the evidence. It responded well to the review: it reproduced the verified checks to three
decimal places, rebuilt the card, added the missing sensitivities, regenerated the data and
figures, and corrected the report. It was persistent: 231 steps, no LLM retries, and it recovered
from a plan-validation rejection, a stuck `tools/gated.sh` wrapper and a plan-review hold.

**Weaknesses.** The cost is high: ~96.6M tokens including 95.3M cache reads and ~119 minutes for a
phase-only partial study. The first pass chose the wrong base card, missed two brief-mandated
sensitivities, misdiagnosed its own transient failure and overclaimed the headline. It did not
validate its own provenance: the correction depended on an external review with independently
derived reference numbers. The harness added friction — a plan-review ceremony held a calculation
for a checkpoint, permits refused commands, an `azoth_plan` open was rejected for missing
falsifiers, `tools/gated.sh` silently failed to launch Python, and the 17-minute phase job exceeded
the 300 s job-output wait and had to be polled while 58 context prunes removed 337.7k tokens.

**Verdict.** DSH is a high-throughput first-draft engine for this scope, not a validator. It is
good at breadth, kernel selection, structured output and rapid repair; it is weak on first-pass
provenance, convergence claims and basis checking. The engineer's review is the control that makes
the output defensible. For a 707 km two-phase restart, OLGA or LedaFlow is required; for a phase
screen, this package is usable with the caveats above.

## Deliverables

| Document | File |
|---|---|
| Engineering report | `report/README.md` |
| Session prompts (original brief and FIX prompt) | [`PROMPTS.md`](PROMPTS.md) |
| P–T envelope and operating path | `figures/phase_diagram.png` |
| CVD liquid-volume plot | `figures/cvd_liquid_volume.png` |
| Phase/CVD/C6+/UMR data | `data/phase_study.json` |
| Saturation curves (card, EOS, T, P) | `data/phase_envelope.csv` |
| CVD points (card, EOS, P, relative liquid) | `data/cvd_liquid_volume.csv` |
| Corrected phase model | `model/phase_study.py` |
| Driver | `model/richgas_study.py` |
| Failed transient evidence (do not use event times) | `data/base_pr_50.csv`, `data/transient_summary.json` |

## Reproduce

From the repository root:

```bash
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode phase
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode tbpcheck
PYTHONPATH=python/src python case-studies/azoth-richgas/model/richgas_study.py --mode sanitize
```

The phase run regenerates the JSON/CSV and both figures and takes about 17 minutes. `--mode
tbpcheck` prints the TBP row payload and the 10 °C dew pressures. `--mode sanitize` replaces
non-finite JSON floats with null after a run. `--mode transient --quick` reproduces the failed
attempt; its event times must not be quoted.

## Verification

The phase values are `partially_verified` azoth results: screening, not design deliverables. The
TBP base reproduces the verified checks (SRK 104.158, PR 100.981, dew 97.755/91.807, CVD
0.00250/0.00207); the databank sensitivity reproduces 99.856/96.889 and 90.906/84.538. The
Beggs–Brill pressure-drop screen is an ad hoc check, not a `--mode`. The transient is an external
driver around azoth kernels and is **not converged**. The critical point and the TBP-card lower
branch are not reported.

## What this package is not

- Not a real asset and not a design deliverable: the geometry, elevation, U-value and flow are
  screening assumptions from the brief.
- Not an operating procedure: no restart ramp, hold time or blowdown rate is recommended.
- Not a transient result: the failed model is evidence of a numerical route, not of line behaviour.
- Not a validated critical point or a TBP-card lower branch.
- Not a DSH benchmark: it is one session on one brief, with the review and correction included.
