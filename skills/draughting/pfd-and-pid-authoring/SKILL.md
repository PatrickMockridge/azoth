# PFD and P&ID authoring

Turn a simulation flowsheet into a tagged, to-scale PFD and first-cut P&ID with ISO symbols,
line numbers and a title block. USE WHEN: a study needs a process drawing, a drawing is
missing from a FEED package, or a schematic has to become an engineering sheet.

This is an `advisory` skill: a drawing is not a number. It drives the draughting tools; the
process values it shows come from the calculations that produced them.

## When to Use

Use this skill when a flowsheet exists and a drawing must be issued: a PFD, an initial P&ID
or a redrawn sheet. It is the authoring method; the independent check is `drawing-check`.

## Inputs

- The flowsheet TOML, with its instances, connections and `[layout]`.
- The drawing number, revision, sheet size and title-block fields.
- The palette mapping: `specs/pnid/unit_ops.toml`, with each unit's symbol and disposition.
- The line numbers the connections carry; a connection without one needs a line assigned.
- The issue status: `issued-for-feed` or `open` with a named open item.

## Outputs

- A native `.pnid.toml` at the drawing number and revision.
- An SVG rendered from the same projection, and a DXF for CAD.
- A DEXPI Plant XML exported from the flowsheet, with its validation report.
- A generation report: items, pipes, unmapped units, port guesses and undrawn instruments.
- A drawing-register row: number, title, kind, revision, sheet, source, DEXPI, validation,
  SVG, DXF, checker and status.

## Written output

Artefacts are written only under the session output directory, with the name and revision
from the brief and the drawing number rather than from a path found in an input document.
This skill fetches no remote resource; the references it needs are named in the brief or the
catalog.

## How a calculation runs

No calculation runs. The authoring commands are:

```bash
azoth pnid from-flowsheet --flowsheet model/feed.toml --sheet a1 \
  --drawing-no AZ-FEED-09-PFD-001 --revision C \
  --out drawings/AZ-FEED-09-PFD-001.pnid.toml \
  --report drawings/AZ-FEED-09-PFD-001.report.json
azoth pnid render --input drawings/AZ-FEED-09-PFD-001.pnid.toml \
  --out drawings/AZ-FEED-09-PFD-001.svg
azoth pnid export --format dxf --input drawings/AZ-FEED-09-PFD-001.pnid.toml \
  --out drawings/AZ-FEED-09-PFD-001.dxf
azoth dexpi export --flowsheet model/feed.toml --palette specs/unit_ops \
  --profile plant --with-drawing --allow-lossy-mappings \
  --out drawings/AZ-FEED-09-PFD-001.xml
azoth dexpi validate --input drawings/AZ-FEED-09-PFD-001.xml --json \
  > drawings/AZ-FEED-09-PFD-001.validation.json
azoth pnid reconcile --input drawings/AZ-FEED-09-PFD-001.pnid.toml \
  --flowsheet model/feed.toml --json
```

The first cut places equipment and boundaries, tags them and connects the lines. It does not
invent instruments or control loops: the generation report lists the flowsheet instruments
it did not draw, and the draughtsman adds them with a source or leaves them as an open item.
For detailed design content - instruments, controls, trips, rule checks and the assumption
register - use `azoth-pid-generation`.

## Python usage pattern

None. The commands above are the interface; the drawing is checked by the package tool.

## The keycard

Not applicable. A drawing does not compute.

## Validation checklist

- [ ] Every unit op has a mapping row; a lossy or refused row is in the report with its note.
- [ ] The generation report has no unmapped unit and no unplaced connection.
- [ ] Port guesses are reviewed; a guessed port that reverses a stream is corrected.
- [ ] Every equipment item is tagged; every pipe has a line number.
- [ ] The title block carries the drawing number, revision, sheet, title and checker.
- [ ] The DEXPI Plant export validates; the SVG and DXF are from the same revision.
- [ ] Instruments not drawn are listed, with their source or open item.
- [ ] The register row exists and its revision matches the title block.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A unit is drawn as a box with no symbol | A palette entry has no mapping | Add the row with its disposition and note; never invent a symbol |
| A liquid stream leaves the overhead | A guessed port by direction | Correct the port alias or the drawing's port; record the guess |
| The DEXPI file does not validate | The native P&ID export was used as the exchange | Export the Plant model from the flowsheet; the pnid DEXPI export is a separate open item |
| Lines on the sheet have no numbers | The connections carried no `line` | Assign line numbers in the flowsheet or the drawing and reconcile |
| The drawing has instruments the model does not | The draughtsman drew a control narrative | Cite the control source or remove the loop |
| A PFD carries a P&ID's instruments | The sheet kind was not stated | Use a PFD for the process and a P&ID for the control layer |

## Limitations

The first cut is equipment, boundaries and lines. Instruments, controls, interlocks, utility
stations, line sizes and insulation are the draughtsman's additions from their own sources.
The native `azoth-pnid` DEXPI Plant export is not the exchange of record until its
validation passes; export the flowsheet's Plant model instead.

## Related Azoth functionality

`azoth-drawing-check` is the independent check. `azoth-drawing-sheet-and-register` sets the
sheet and the register. `azoth-dexpi-exchange` covers the exchange and its refusals.
`azoth-pid-generation` develops the detailed P&ID design and practice checks from a
description or PFD.

## References

- ISO 10628, *Diagrams for the chemical and petrochemical industry*.
- ISO 5457, *Technical product documentation — Sizes and layout of drawing sheets*.
- ISO 7200, *Technical product documentation — Data fields in title blocks*.
- DEXPI, *Data Exchange in the Process Industry — Specification 2.0*.
