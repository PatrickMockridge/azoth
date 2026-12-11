# Deliverable contracts

Define and check the definition of done for an engineering deliverable, the independent
checker who signs it, and the evidence that closes it. USE WHEN: a study is about to
delegate a drawing, a calculation sheet, a data analysis, a figure, an economics table, a
risk register row, a report or a FEED package, or a delivered artefact must be accepted or
rejected before the report is issued.

This is an `advisory` skill: it produces no azoth number. It defines the artefact, the
check and the record; the producing skill supplies the numbers and their provenance.

## When to Use

Use this skill when a task is about to be delegated, when a lead returns an artefact, when
an independent checker is asked to sign, or when a FEED package is about to be sealed. It
is the contract between the planner, the producing lead, the checker and the report.

## Inputs

- The question the artefact answers and the decision it supports.
- The artefact type and its required parts from the table below.
- The inputs, their units and their sources.
- The acceptance checks and the tests or commands that evidence them.
- The name of a checker who did not produce the artefact.
- The stop conditions that end the task without an artefact.

## Outputs

- A recorded delegation contract: subject, owning lead, question, inputs with units and
  sources, required artefacts, acceptance checks, checker, blocked-by, stop conditions and
  budget.
- A delivered record for each artefact: path, checker, verdict and evidence.
- A close-out in which every contract is delivered or carried with a reason, and no
  artefact is signed by its producer.

| Artefact | Required parts | Acceptance checks | Independent checker |
|---|---|---|---|
| Drawing | Drawing number and revision; sheet size; title block; ISO symbols; DEXPI XML and its validation; DXF; SVG; drawing register row | The DEXPI profile matches the drawing kind; the title block is complete; every item is tagged; every pipe carries a line number; the register revision matches the title block; no invented control loop | Drawing checker |
| Calculation sheet | Sheet number, revision and preparer/checker; question; inputs with units and sources; method and source; equations; outputs with units; checks; provenance; reproduction command or notebook | The sheet re-executes to the recorded outputs within the stated tolerance; every input has a unit and a source; every warning and range check is carried; a screening rung is labelled as such | Calculation checker |
| Data analysis | Question; dataset and processing log; assumptions; table or figure with units and source; sensitivity; reproducible script or notebook | Row counts and units reconcile; randomness is seeded; the notebook executes; the analysis answers the stated question and no other | Data scientist |
| Figure | Quantity, units, source and caption; generation script and data file; PNG and SVG | Axes, units, labels and caption agree; the plotted values trace to the named source; both formats are issued | Data visualiser |
| Economics table | Basis; estimate class; central, low and high for each metric with the band source; sensitivities; quantified contingency and conditional statements | No point value at a conceptual or FEED stage; the band is applied to the cost estimate and propagated by rerunning, never to the result directly; a blocking open risk makes the headline conditional | Calculation checker or planner assistant |
| Risk register row | Source; status; owner; severity and likelihood; cost and schedule impact with basis; coverage; headline gate; action | Every high open review row is present; a cost impact has a calculation, vendor or stated judgment basis; coverage is stated; a `none` coverage that affects a headline blocks it | Calculation checker or planner assistant |
| Report | Answer-first structure; evidence index; generated headline and uncertainty tables; open risks carried; Risk and assurance table; review record | Every headline has a value, range, units, source and artefact; every limit and warning is carried; the report revision matches the manifest | Report editor |
| FEED package | Manifest and index; all required folders; checksums; every artefact checked | The package validator passes; no blocking risk; every contract is delivered or carried; report, drawing and manifest revisions agree | Planner assistant |

## Workspaces

`agents/deepseek/workspaces.toml` is the one registry: the launcher validates it, the guard
enforces it at contract and write time, and `azoth.feed package` validates the manifest
against it. A contract artefact is a **stem** under its workspace root, or a single file for
the single-file kinds; the required files follow from the stem.

| Kind | Workspace | Path | Required files | Checker |
|---|---|---|---|---|
| `drawing` | `drawings/` | stem | `.pnid.toml`, `.xml`, `.validation.json`, `.dxf`, `.svg` | `azoth-drawing-checker` |
| `calculation-sheet` | `calculations/` | stem | `.md`, `.ipynb`, `.record.json` | `azoth-calculation-checker` |
| `figure` | `report/figures/` | stem | `.svg`, `.png` | `azoth-data-visualiser` |
| `data-analysis` | `data/` | stem | `.ipynb` | `azoth-data-scientist` |
| `economics-table` | `economics/` | file | — | `azoth-calculation-checker` |
| `risk-row` | `risks/` | file | — | `azoth-calculation-checker` |
| `report` | `report/` | file | — | `azoth-report-editor` |
| `package` | study root | file | `manifest.toml`, `evidence.toml`, `README.md` | `azoth-planner-assistant` |

The hard write gate: the planner cannot write a producer workspace; a lead or specialist
can write only a path its started contract names, including the required suffixes of a
stem. A write outside the contract is refused in the transcript, not discovered at the
package check. Inputs (`model/`, `hazop/`, `materials/`) are not gated.

## How a calculation runs

No azoth calculation runs. This is the method for recording a contract, checking an
artefact against it and closing the record. The producing skill runs the calculations and
writes the provenance.

## Python usage pattern

None. The contract and the delivered record are plan state and package files, not a
calculation.

## The keycard

Not applicable. The keycard belongs to the calculations the artefact cites.

## Validation checklist

- [ ] Every contract names a producing lead, at least one artefact, acceptance checks and a
      checker who is not the lead.
- [ ] Every input carries a unit and a source.
- [ ] Every artefact returned is the path the contract named, with a checker verdict and
      evidence.
- [ ] The path sits in its kind's workspace, names a stem, and carries the required file
      set; the checker is the workspace's checker.
- [ ] No artefact is signed by its producing lead.
- [ ] Every open contract is delivered or carried with a reason before the report or the
      package is sealed.
- [ ] The report's headline table is generated from the evidence and economics artefacts;
      no headline number is typed into prose without a row.
- [ ] The Risk and assurance table lists the contracts, checker verdicts, open items and the
      economics gate.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A lead returns a bare number | The task had no artefact contract | Record the contract, name the artefact, and refuse the number |
| The producer also signs | No independent checker was named | Name a checker from another role; the producer's self-check is not a sign-off |
| A drawing looks issued but has no DEXPI file | The old schematic path was followed | Produce the DEXPI and DXF, validate them, then issue |
| A calculation sheet exists but has never run | The sheet was written after the answer | Generate it from the record and execute the reproduction before checking |
| Every open risk blocks the report | Coverage was not distinguished | State `estimate-band`, `contingency` or `none`; only `none` blocks |
| The package has files no manifest names | The folder was assembled by hand | Build the manifest from the artefacts; the validator refuses unlisted files |

## Limitations

This is a method for contracts and checks. It cannot verify a calculation, a drawing or a
hash; the checker does that. It cannot make a weak artefact acceptable, and it does not
replace the reviewer or the second signature.

## Related Azoth functionality

The calculation sheets, drawings, economics tables and package validator are described in
the draughting, engineering-data, field-development and reporting skills. The planner
assistant enforces the contract, checker and package completeness at its pre-report stage.

## References

- ISO 7200, *Technical product documentation — Data fields in title blocks and document
  headers*.
- ISO 5457, *Technical product documentation — Sizes and layout of drawing sheets*.
- AACE International Recommended Practice 18R-97, *Cost Estimate Classification System*.
- ASME B31.12, *Hydrogen Piping and Pipelines*.
- ISO 15156, *Petroleum and natural gas industries — Materials for use in H2S-containing
  environments in oil and gas production*.
