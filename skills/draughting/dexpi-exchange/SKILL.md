# DEXPI exchange

Export a flowsheet or a drawing as DEXPI 2.0, validate the file, and read a partner's file
back. USE WHEN: a drawing must be exchanged with a CAD or CAE tool, a DEXPI file must be
validated, or an imported file must be read as a flowsheet scaffold.

This is an `advisory` skill: it moves data, it does not compute. The values in the exchange
are the values the calculation produced; nulls in the exchange are nulls, not defaults.

## When to Use

Use this skill at the boundary between azoth and a Plant/Process tool: the first export, a
round trip, a partner's file, or a validation failure. The drawing authoring skill produces
the sheet; this one exchanges it.

## Inputs

- The flowsheet TOML and the palette (`specs/unit_ops`).
- The profile: `process` for a PFD/BFD, `plant` for a P&ID.
- The mapping table and its dispositions: `specs/dexpi/process_units.toml`,
  `specs/dexpi/plant_units.toml`.
- A partner DEXPI or Proteus file, when reading.

## Outputs

- A DEXPI 2.0 XML file and an export report: tagged items, segments, drawing groups, and
  every lossy or refused mapping.
- A validation report: semantic rules, and the XSD check when `xmllint` is available.
- An imported flowsheet scaffold: instances, connections, line numbers and instruments; no
  composition and no parameters.
- A findings list for a mapping that had to be lossy or refused.

## How a calculation runs

No calculation runs. The exchange commands are:

```bash
azoth dexpi export --flowsheet model/feed.toml --palette specs/unit_ops \
  --profile plant --with-drawing --allow-lossy-mappings --out drawing.xml
azoth dexpi validate --input drawing.xml --json > drawing.validation.json
azoth dexpi import --input partner.xml --palette specs/unit_ops --out scaffold.toml
azoth dexpi view --input drawing.xml --palette specs/unit_ops --json
```

A refusal is the answer: `lossy_mapping` names the unit and the class it would have used;
add `--map unit_ops.x=Plant/...` only when a reviewer has accepted the class, or leave it
refused and record the unit as an open item.

## Python usage pattern

```python
from azoth import dexpi

xml, report = dexpi.export_process(document, palette, options)
assert dexpi.validate(xml)["semantic"] == "valid"
```

The Python and CLI doors are the same crate; use whichever the study owns.

## The keycard

Not applicable. The exchange carries no thermodynamic data.

## Validation checklist

- [ ] The profile matches the drawing: `process` for a PFD, `plant` for a P&ID.
- [ ] The import URIs are the 2.0.0 or 2.0.1 models; the validator accepts both.
- [ ] Every lossy mapping is in the export report with its note.
- [ ] A refused mapping is an open item, not a hand-written override.
- [ ] The semantic validation has no error; the XSD check is recorded when it ran.
- [ ] Tags, line numbers and instruments in the file are the model's, not additions.
- [ ] An imported scaffold names its missing composition and parameters as gaps.
- [ ] The file is DEXPI 2.0; Proteus is read-only and projects to the 2.0 Plant model.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A hand-written XML "fixes" a refusal | The mapping was refused and edited around | Restore the refusal, record the unit, and find a reviewed class |
| The file validates but the units are missing | The Process profile was used for a P&ID | Export the Plant profile |
| A round trip loses the composition | DEXPI carries topology, not fluid data | Keep the composition in the flowsheet and the keycard, not the exchange |
| A Proteus file is exported as if native | The import path was skipped | Read Proteus, project to 2.0 Plant, then write |
| The validator rejects a 2.0.1 import | An old validator pinned 2.0.0 only | This port accepts both; update the tool rather than downgrading the file |

## Limitations

DEXPI carries the plant model and a drawing package, not the process state. The exchange is
not a simulation and does not prove a design; it is a handoff. A named CAE round trip is a
qualification, not a property of the file.

## Related Azoth functionality

`azoth-pfd-and-pid-authoring` produces the sheet and the flowsheet export;
`azoth-drawing-check` checks the result. The package validator reads the validation report.

## References

- DEXPI, *Data Exchange in the Process Industry — Specification 2.0*.
- IEC 62424, *Representation of process control engineering requests in P&I diagrams*.
- ISO 15926, *Integration of life-cycle data for process plants*.
