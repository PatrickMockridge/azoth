# Drawing sheet and register

Lay a drawing on a bordered ISO sheet, complete its title block and keep the register that
indexes every issued sheet. USE WHEN: a drawing is about to be issued, a revision changes,
or the drawing set's index must be assembled for a FEED package.

This is an `advisory` skill: it sets the sheet and the record, not a number.

## When to Use

Use this skill after the drawing content exists and before it enters the package. The sheet
and the register are how a set of drawings is navigated and checked.

## Inputs

- The native drawing document and its projection.
- The sheet size: A0, A1, A2, A3 or A4.
- The drawing number, title, revision, date, owner, project, plant, designer and checker.
- The drawing kind: PFD, P&ID, BFD, datasheet or schedule.
- The issue status and any open item the sheet carries.

## Outputs

- A sheet with the ISO 5457 frame, zone grid, centring marks and title block.
- A revision table with the current revision and its description.
- A register row in `drawings/register.toml`:

```toml
schema = "azoth.drawings/1"
case = "AZ-FEED-09"

[[drawing]]
number = "AZ-FEED-09-PFD-001"
title = "Process flow diagram"
revision = "C"
sheet = "A1"
kind = "pfd"
source = "model/feed09.toml"
dexpi = "drawings/AZ-FEED-09-PFD-001.xml"
dexpi_profile = "plant"
validation = "drawings/AZ-FEED-09-PFD-001.validation.json"
dxf = "drawings/AZ-FEED-09-PFD-001.dxf"
svg = "drawings/AZ-FEED-09-PFD-001.svg"
pdf = "drawings/AZ-FEED-09-PFD-001.pdf"
checked_by = "azoth-drawing-checker"
status = "issued-for-feed"
open_items = []
```

## How a calculation runs

No calculation runs. `azoth pnid from-flowsheet` takes the sheet size and title-block
options; `azoth pnid render` draws the frame and title block from the projection;
`azoth pnid check` reports the sheet's findings. A multi-sheet set has a manifest
(`set.toml`) written by the P&ID design projection; `azoth pnid set check` checks the
connector pairs, the single-sheet tags, the line numbers and the `X OF Y` title-block
numbering across the set, `azoth pnid set render` writes one SVG per sheet, and
`azoth pnid set export --format dexpi` writes the combined Plant/Diagram package. A PDF is
converted from the SVG with the office converter when one is available.

## Python usage pattern

None. The register is TOML and the package validator reads it.

## The keycard

Not applicable.

## Validation checklist

- [ ] The sheet size is one of the ISO A series and the frame is drawn once.
- [ ] The title block carries owner, project, plant, title, number, revision, scale, date,
      sheet, designer and checker.
- [ ] The revision table names the current revision and its description.
- [ ] The drawing number is unique in the register and the case prefix is present.
- [ ] The register names the source, DEXPI, validation, SVG, DXF and optional PDF.
- [ ] The register revision equals the title block and the report revision.
- [ ] An `open` drawing names its open item; an `issued-for-feed` drawing has none.
- [ ] The checker who signs is not the draughtsman.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| Two drawings share a number | The register was not the source of numbers | Allocate the next number in the register, then title the sheet |
| The title block revision and the register disagree | Two issue paths | Fix one and regenerate both |
| A PDF is present but no SVG | The raster was shipped without the vector | Issue the SVG and DXF; the PDF is a convenience |
| The sheet has no revision table | The title block was filled but not the revision history | Add the revision row with its description |
| An open drawing is listed as issued | Status was typed | Set `open` and name the item in the register |

## Limitations

The sheet does not prove the process; the drawing check does. The register indexes the set;
it does not replace the package manifest, which also carries calculations, economics and
risks.

## Related Azoth functionality

`azoth-pfd-and-pid-authoring` produces the drawing; `azoth-drawing-check` signs it;
`azoth-feed-package` carries the register into the manifest.

## References

- ISO 5457, *Technical product documentation — Sizes and layout of drawing sheets*.
- ISO 7200, *Technical product documentation — Data fields in title blocks*.
- ISO 7574, *Technical drawings — Drawing revisions*.
