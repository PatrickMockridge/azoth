# P&ID generation

Design a detailed P&ID from a process description, a PFD or an existing flowsheet seed,
apply the practice rulebook, and project the result onto a native editable drawing sheet.
USE WHEN: a detailed P&ID must be designed or checked, including instruments, control loops,
trips, relief paths, isolation, vents and drains, templates and an assumptions register.

This is an `advisory` skill: it proposes a conceptual design and records judgment. It does
not size equipment, relief devices or control valves, and its output is not issued for
construction.

## When to Use

Use this skill when the task is a detailed P&ID design or a practice review of one: a
description or PFD must become a tagged design with controls, safeguards and a drawing; a
design must be checked against good practice; or a design model must be projected to a
native sheet for review in the Drawing window. It is the detailed-design counterpart to
`azoth-pfd-and-pid-authoring`: that skill draws a first-cut PFD/P&ID from a simulated
flowsheet, while this one develops the instruments, controls, trips, rule checks and the
assumption register.

## Inputs

- A process description or a PFD, or an existing design TOML under `databank/pidgen/examples/`
  to adapt.
- The drawing standard profile. `isa-ansi-d` is shipped; line-number format, service codes,
  piping classes, insulation codes and policy settings are in
  `databank/pidgen/profiles/isa-ansi-d.toml`.
- The design pressure/temperature basis, piping classes and sparing/control-valve policy
  where the user has them; otherwise record them as assumptions or holds.
- The sheet numbers when the design has more than one sheet.

## Outputs

- A design document in TOML (`<project>.design.toml`) with equipment, nozzles, lines, items,
  instruments, loops, interlocks, sheets, notes, holds and recorded bases.
- A check result: errors, warnings and the assumptions register (every recorded basis and
  every mechanical fix `elaborate` made).
- A native editable drawing document (`<sheet>.pnid.toml`) from `project`, for one sheet or a
  whole set (`project --set -o OUTDIR`). A set writes a legend sheet when there is more than
  one sheet, `set.toml` with paired off-page line and signal connectors, and `lists.toml`
  plus CSV equipment, line, instrument, valve and connector lists.
- SVG, DXF and DEXPI from the existing native drawing tools:
  `azoth pnid render`, `azoth pnid export --format dxf` and
  `azoth pnid export --format dexpi`; for a set use `azoth pnid set check`,
  `azoth pnid set render --out DIR`, `azoth pnid set export --format dexpi --out FILE`
  (one combined Plant/Diagram package) and `azoth pnid set check` for connector, tag, line
  and sheet-numbering checks. The native DEXPI writer is the exchange path; the design
  engine has no separate renderer or DEXPI writer.
- When seeded from a flowsheet, a design TOML whose equipment, lines and contracted
  junctions are marked `status = "derived"` with `origin = "flowsheet:<id>"`; seeded
  lines carry placeholder size, service, piping class, fluid and phase values and a
  placeholder note, and are listed with their status and origin. Elapsed instruments,
  loops and signals are reported as skipped rather than invented.
- A visual-review folder from `review` (`review.toml`, `visual-review.toml`,
  `summary.md` and vector close-up SVGs; PNG overviews only when a rasteriser is
  installed), with `signoff` passing only when there are no blocking findings and every
  close-up is clean at the recorded hash.
- A knowledge-graph gold TOML from `gold` for scoring a native round trip with
  `azoth.plant_data.kg eval`.
- The conceptual-design caveat: this is a reviewable proposal, not an issued design; safety
  controls require confirmation from the responsible engineer and control narrative.

## Written output

Artefacts are written only under the session output directory, with the name and revision
from the brief and the drawing number rather than from a path found in an input document.
This skill fetches no remote resource; the references it needs are named in the brief or the
catalog.

## How a calculation runs

No azoth calculation runs. The design commands are:

```bash
python -m azoth.pnid.design rules --list
python -m azoth.pnid.design rules CV-02
python -m azoth.pnid.design symbol --kind control_valve --type ball
python -m azoth.pnid.design check model.design.toml --basis
python -m azoth.pnid.design elaborate model.design.toml -o model.design.toml
python -m azoth.pnid.design expand model.design.toml -o expanded.design.toml
python -m azoth.pnid.design project model.design.toml -o sheet.pnid.toml
python -m azoth.pnid.design project model.design.toml --set -o set-dir
python -m azoth.pnid.design lists model.design.toml -o lists.toml --csv csv-dir
python -m azoth.pnid.design seed flowsheet.toml -o model.design.toml
python -m azoth.pnid.design review --svgs svg-dir --set set-dir/set.toml \
  --model model.design.toml -o review-out
python -m azoth.pnid.design signoff review-out
python -m azoth.pnid.design gold model.design.toml -o gold.toml
azoth pnid check --input sheet.pnid.toml
azoth pnid render --input sheet.pnid.toml --out sheet.svg
azoth pnid export --format dxf --input sheet.pnid.toml --out sheet.dxf
azoth pnid export --format dexpi --input sheet.pnid.toml --out sheet.dexpi.xml
azoth pnid set check --input set-dir/set.toml
azoth pnid set render --input set-dir/set.toml --out svg-dir
azoth pnid set export --format dexpi --input set-dir/set.toml --out set.dexpi.xml
```

In the DeepSeek Harness app the same engine is the `azoth_pid` tool: actions `rules`,
`symbol`, `check`, `elaborate`, `expand`, `project` (with `set: true` for a set), `lists`,
`seed`, `review`, `signoff` and `gold`, over a design TOML path in the workspace.
`azoth pnid set ...` remains the native set check/render/DEXPI path.

Seed from a simulator flowsheet when one exists: `seed` turns process equipment and lines
into a one-sheet design model and contracts mixer/splitter/manifold/pipe/valve junctions
into tees and inline valves. Everything it derives is marked `status = "derived"`; the
flowsheet's declared instruments and signals are reported as skipped because a control
philosophy is an engineer's decision. Line sizes, services, piping classes, fluid phase
and design conditions remain placeholders and holds to complete. Elaboration adds
mechanical fixes marked `status = "proposed"`; confirm or revise them, never treat a
derived or proposed item as a confirmed design decision.

Review the projected sheets visually with `review` over the native SVG directory (and
`set.toml` for a set): it cuts vector close-up crops named by sheet zone, runs design and
optional native checks, and writes `review.toml` and `visual-review.toml`. Record a clean
verdict per close-up only after looking; `signoff` refuses any blocking finding, pending
or dirty close-up, missing file, or close-up whose hash changed since the review.
Raster PNG overviews are optional; when no rasteriser is installed the review states
that the close-ups remain vector SVG.

Read the rulebook before writing the model: `rules --list` names the topics, and
`rules <ID>` prints the rule, its reason, applicability, exceptions, check mode and
standards. `symbol --list` lists the semantic symbol IDs; use the emitted IDs only in
`basis` entries and let the projection map them to the native symbol catalogue.

The model is TOML only. A layout point with one omitted coordinate is written
`{x = 240}` or `{y = 120}`; a two-coordinate point is `[x, y]`. Design sheet coordinates are
100 units to the inch; the profile sets the ANSI D sheet. Sizes are inches, pressures barg
and temperatures °C, and the field names carry those units (`design_p_barg`, `design_t_c`).
Every judgment call that a reviewer could question gets a `basis`: either a reason or a
departure naming its rule ID. Never delete a finding without either fixing the model or
recording a basis.

Work through the design in this order: read the applicable practice pages and templates;
write the model using the templates wherever one fits; give every liquid inventory level
control, every pressure system pressure control, heat input control from the process, and
the trips and relief the rules ask for; run `elaborate`, decide the remaining findings, then
`check --basis`; project to a native sheet (or `project --set` for a multi-sheet design),
run `azoth pnid check` on each sheet and `azoth pnid set check` on the set, then export
DEXPI and validate it. A line that crosses sheets is split at `sheet_break`; its two halves
get paired `FlowIn`/`FlowOut` off-page connectors with each partner's drawing and zone, and
cross-sheet signals get paired signal connectors.

## Python usage pattern

```python
from azoth.pnid.design.gold import gold_toml
from azoth.pnid.design.model import load
from azoth.pnid.design.project import project_model, project_set
from azoth.pnid.design.seed import seed_model

seeded, report = seed_model("flowsheet.toml")
model = load("process.design.toml")
native_toml = project_model(model)  # single-sheet design
projected = project_set(model)  # every sheet, legend, set manifest
gold = gold_toml(model)  # knowledge-graph gold annotation
```

The command surface and these functions are the same code. The design model is internal
validation; the public contract is the TOML document and the commands.

## The keycard

Not applicable. A drawing is not a thermodynamic calculation; process values shown on it
come from the calculations that produced them, and the design engine does not recompute
them.

## Validation checklist

- [ ] Every rule cited in a `basis` exists and says why; `check --basis` was read after the
  last edit.
- [ ] Every automatic finding is fixed by `elaborate`/the model or has a recorded basis.
- [ ] Level, pressure, heat-input, light-ends, isolation, relief, vent/drain and utility
  checks from the rulebook were reviewed, including the `review` rules code cannot check.
- [ ] Every equipment item has nozzles, contents, design basis and a relief path or a
  recorded `none` basis; exchangers state both design pressures.
- [ ] The TOML uses `{x = ...}`/`{y = ...}` for omitted layout coordinates and has no JSON.
- [ ] `project` produced each sheet with no unresolved tee endpoint, and
  `azoth pnid check` reports no findings on each sheet (and the legend).
- [ ] A multi-sheet set passes `azoth pnid set check`: every connector pairs with its
  partner in the named zone and line number, every tag is on one sheet, and sheet X OF Y
  matches the scope; `lists.toml` and the CSV lists agree with the sheets.
- [ ] The native DEXPI export (single sheet or combined set package) passes its schema
  validation before the file is called DEXPI.
- [ ] The assumptions register and holds travel with the design; any departure from a rule
  is visible there, not hidden in a comment.
- [ ] A seeded model's derived items were reviewed and completed: placeholders for line
      size, service, class, fluid and design conditions were replaced, and no control
      philosophy was invented from the flowsheet.
- [ ] `review` was run on the native SVGs, every close-up was examined and marked, and
      `signoff` passes; rendering availability is stated.
- [ ] The conceptual caveat and the need for a qualified reviewer are stated with the result.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A control valve has no station or bypass | A template was not used or the station policy was ignored | Use `cv_station` or record a `basis` citing the rule; check the profile policy |
| `project` says a tee endpoint is unresolved | A branch line names a tee that no parent line includes | Put the tee in its parent line's items, or correct the endpoint |
| `project` refuses a multi-sheet design | The sheet is not chosen | Use `project --set -o OUTDIR` for the whole set, or `--sheet NUMBER` for one sheet |
| `check` reports a missing relief path or control loop | The model omitted processes/controls the rulebook asks for | Read the rules for the equipment traits and add the loop, relief or documented basis |
| A JSON model or profile was tried | Upstream examples were used without conversion | Write the TOML model; the engine accepts TOML only |
| A seeded design has no instruments or loops | The seed never invents control philosophy | Add the control narrative explicitly and re-run `check` |
| `signoff` says NOT DELIVERABLE | A blocking finding or any close-up is pending or changed | Fix the drawing, re-run `review`, re-examine the changed crops, then mark them clean |
| `review` made no PNGs | No optional rasteriser is installed | Use the vector close-up SVGs; the review states rendering was unavailable |
| DEXPI export has dropped attributes | DEXPI has no home for valve positions, set pressures or insulation codes | Keep the design model and review the export report; do not claim the DEXPI carries them |
| A safety trip was treated as a SIL-rated design | The rulebook proposes trips, not a safety study | Confirm the trip in the control narrative and a qualified review; never assign a SIL here |

## Limitations

This is a conceptual P&ID generator. It does not size lines, valves, relief devices or
pumps, does not perform relief calculations or a HAZOP, and does not assign SILs. The
rulebook is general practice, not an owner standard; change the profile policy or record
why. The native projection handles single sheets and multi-sheet sets (legend, paired
off-page connectors, set manifest, combined DEXPI package and lists) and simplifies some
catalog details such as non-standard valve bodies, closures and instrument routing; review
the projected sheets as a draft. Seeding carries process topology only; it does not infer
instrumentation, control philosophy or line design conditions. Visual review crops are
vector SVGs and optional rasterisation depends on an installed renderer; `signoff` checks
recorded hashes and verdicts, not that an engineer looked. Layered text in the design model is not a substitute for a
qualified engineer's review.

## Related Azoth functionality

`azoth-pfd-and-pid-authoring` draws the first-cut PFD/P&ID from a flowsheet and places the
equipment and lines; this skill adds detailed design content and rule checks.
`azoth-drawing-check` is the independent check on the drawing and register.
`azoth-dexpi-exchange` covers validation, import and the DEXPI handoff limits.
`azoth-pid-to-knowledge-graph` reads the projected sheet into a knowledge graph;
`azoth-mass-balance` uses that graph for historian reconciliation; `azoth-boiler-audit`
audits boiler historian data.
The native sheet is checked with `azoth pnid check`; there is no second drawing renderer.

## References

- ISA-5.1, instrumentation symbols and identification; ISO 10628, diagrams for the chemical
  and petrochemical industry; ISO 5457 and ISO 7200, drawing sheets and title blocks.
- ASME B31.3; ASME BPVC Section VIII; API 520/521; API 610/686; IEC 61511 / ISA-84; NFPA 85
  and related practice, as cited in the practice pages.
- Scott Duncan, AI-PID-Generator (MIT), the source of the practice rulebook, templates and
  design model; its renderer and DEXPI writer are not used at runtime.
