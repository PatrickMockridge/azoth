# Calculation write-up

Turn a harness run record into a checkable calculation sheet: inputs, method, outputs,
checks, provenance and a notebook that re-runs it. USE WHEN: a FEED package needs a
calculation sheet, a result must be written up for a report, or a loose script must become a
deliverable.

This is an `advisory` skill: it writes up a number the calculation already produced. It
never derives a new one.

## When to Use

Use this skill after the calculation has run and before the report is assembled. The sheet is
the unit a checker reproduces; a script is not.

## Inputs

- The harness run record: id, inputs, result, warnings, provenance and hashes.
- The spec: inputs and outputs with units, assumptions, source and references.
- The input sources: one source per input value, from the contract or the intake dossier.
- The sheet number, revision, preparer and checker.

## Outputs

- `<CALC>.md`: the sheet, with the sections below.
- `<CALC>.ipynb`: an executed notebook that re-runs the record and asserts the outputs.
- `<CALC>.record.json`: the record the sheet was rendered from.
- A checker record: the sheet re-executed, the outputs matched, the warnings carried.

## How a calculation runs

The record is written by the harness, not typed:

```bash
python -m azoth.harness run <calc-id> --inputs-json '{...}' --pretty \
  > model/records/<calc-id>-1.json
python -m azoth.feed sheet --records model/records --out calculations --execute
```

A multi-step procedure (a root-find, a sweep) gets a procedure sheet that cites the records
it used and the command that produced them; it is not forced into one id.

## Python usage pattern

```python
from azoth.feed.sheets import write_sheet

paths = write_sheet(record, Path("calculations"), name="CALC-001")
```

`write_sheet` renders the markdown, the notebook and the record; `execute_notebook` runs the
notebook and fails on a mismatch.

## The keycard

The keycard belongs to the calculation and is named in its record. The sheet carries the
record's provenance, not a second copy of the card.

## Validation checklist

- [ ] The header names the calculation, sheet number, revision, preparer and checker.
- [ ] The purpose answers what the calculation is for.
- [ ] The method names the spec's assumptions and source; no equation is invented.
- [ ] Every input has a value, a unit and a source; a missing source is visible.
- [ ] Every output has a unit and the verification rung.
- [ ] Warnings, skipped checks and convergence are carried.
- [ ] The provenance carries the spec hash, backend and record hash.
- [ ] The reproduction command is exact and the notebook executes.
- [ ] The limits say what the result does not establish.
- [ ] A screening result is labelled, not presented as design.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| The sheet exists but no record does | It was written after the answer | Run the calculation, save the record, render the sheet |
| An input has no source | The value was typed | Trace it to the contract or the dossier, or mark it a gap |
| The notebook prints but does not assert | The comparison was left out | Assert the outputs against the record |
| A point value in a FEED headline | The range was not generated | Use the economics band or the sensitivity; do not type a point |
| A script is presented as the calculation | The record path was skipped | Render the sheet; the script is an internal tool |

## Limitations

The sheet proves reproducibility and traceability, not that the model is right for the
physics; the spec and the reviewer do that. It cannot source an input the study did not
source.

## Related Azoth functionality

`azoth-run-calculation` runs the id; `azoth-calculation-check` is the independent check;
`azoth-result-uncertainty` bands the headline; `azoth-feed-package` lists the sheet.

## References

- ISO 80000, *Quantities and units*.
- The calculation's own spec and its referenced standard.
