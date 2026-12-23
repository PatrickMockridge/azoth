# The P&ID editor

`azoth-pnid` is a Rust port of [OpenPnID](https://github.com/DravenYe/OpenPnID) at
`4dd152a4121948a25197cc0f0e1e157e7e2232b6`, pinned on 2026-11-27. It is the fourth document
the editor opens: a P&ID whose items carry DEXPI classes, whose pipes are
`PipingNetworkSegment`s, and which exports DEXPI 2.0.1 Plant and Diagram packages. The
Drawing window edits it in the browser and inspects any DEXPI drawing beside it.

There is **no Python mirror**. This is an editor, not a calculation: the second
implementation is OpenPnID itself at the pin, read as the oracle in `validation/openpnid/`.
A capture is the expected answer, and a Rust change that disagrees with one is refused by
the scoped tests.

## The document

The native save is TOML, `schema_version = 1`, in millimetres, Y up, with the sheet origin
at the bottom-left. `PnidDocument` holds items, pipes, line records, relations, actuations,
balloons, signals, trips and notes. Each item keeps its DEXPI class, its tag, its ports and
its datasheet attributes; each pipe keeps its line number, fluid code, nominal diameter,
piping class, insulation, slope and, when pinned, its route.

The document is **DEXPI-semantic but typed for editing**. It is not `azoth-dexpi::Drawing`:
that drawing is presentation, y-down and normalised, and routing the editor through it
would lose the sheet coordinates the editor edits. The exchange crate remains the reader,
writer and viewer for the DEXPI files themselves.

## Symbols and geometry

The 143 vendored symbol files are compiled into a table by `tools/gen_pnid_symbols.py`.
Every file keeps its upstream SHA-256 and `source` in `databank/openpnid/manifest.toml`;
`tools/check_pnid_manifest.py` holds the tree and the manifest to each other. The files are
distributed under AGPL-3.0-only, with DEXPI e.V. attribution for the 23 whose own `source`
says CC BY 4.0; the upstream README's 29/93/20 aggregate does not match the per-file record.

The projection is the one geometry. It resolves a document into the sheet's absolute frame,
items, pipe routes and jump arcs, labels, pipe marks, balloons, valve bubbles, instrument
lines, trips and notes; the canvas, the DXF writer and the print view all read that. The
layout follows OpenPnID's `layout.py`: label placement, line lettering, the ISO 5457 frame,
the zone grid and the ISO 7200 title block and revision table.

Routing is the upstream router — plain L first, then obstacle detours and parallel lanes,
with its cost weights and deterministic tie-breaks. The UI never routes: a drag draws an L
preview, and the document's route is what is redrawn.

## Editing

The commands are structure edits: place, move, move-many, rotate, mirror, delete,
delete-many, duplicate, attribute and line-field updates, connect, insert-on-pipe, branch,
set-route, reverse, align-flow, batch, nozzle add/remove/update, add-nozzle-at, title block,
pull-in, the balloon, signal, trip and note edits, actuate, wire and set-off-page. A
refused command leaves the document unchanged and is an exception at the boundary; a
command naming something absent is a no-op and the check panel is the answer. Undo is a
snapshot stack, depth 40.

The authoring checks are all eleven of `Drawing.issues`: open nozzles, unattached
actuators, dangling signal connectors, interlock input and output, trip drivers, backwards
one-way components, pipes drawn against the flow, off-sheet objects, unbridged crossings
and a sheet with no piping.

## Exchange

- **DEXPI 2.0.1** is written through `azoth-dexpi::writer`: the Plant model, the Diagram,
  the shape catalogue, the instrument functions, sensing and driving links, signal lines,
  trips, connectors, loops, notes, actuations, insulation, slope and off-page connector
  numbers. `material`, `design_p`, `design_t` and the off-page object reference have no
  native home and are named in the export report.
- **Proteus / DEXPI 1.x** is read into the native document. A construct the reader does not
  know is reported, not guessed at.
- **DXF** is written as R2000 ASCII, with the sheet frame, items, pipes, marks, labels,
  instrument lines, balloons, trips and notes on the OpenPnID layers and the DEXPI identity
  in XDATA. Handles and timestamps are fixed, so the same view writes the same bytes.
- **PDF** is the browser's print path on the rendered sheet; no PDF writer is bundled.

## Design layer

`python -m azoth.pnid.design` is the Python design engine over the native document: it
validates a TOML design model, applies the practice rulebook, expands templates, reports
the assumptions register and projects a design into native `PnidDocument` sheets. The
design model is intent (equipment, lines, instruments, loops, interlocks); the native
document is the editable drawing. A multi-sheet design splits at sheet breaks, pairs
`FlowIn`/`FlowOut` off-page line and signal connectors with each partner's drawing and
zone, writes a legend when there is more than one sheet, and emits a `set.toml` manifest
plus the equipment, line, instrument, valve and connector lists. A design model can be
seeded from an azoth flowsheet TOML: derived equipment and lines are marked
`status = "derived"` with a `flowsheet:` origin, junction units are contracted into tees or
inline valves, and a flowsheet's declared instruments and signals are reported as skipped
rather than inventing a control philosophy. Seeded lines carry placeholder size, service,
piping class, fluid and phase values with a placeholder note; the line, equipment and
valve lists carry status and origin so a derived placeholder cannot read as authored data.
Mechanical fixes added by `elaborate` are marked `status = "proposed"`. `review` cuts vector close-up crops of native SVG sheets and
writes `review.toml` and `visual-review.toml`; `signoff` passes only when there are no
blocking findings and every close-up is clean at its recorded hash. `gold` writes a
knowledge-graph annotation for scoring a native round trip. The projection is one-way; the
sheets, SVG, DXF and DEXPI leave through the doors below, so there is no second renderer or
DEXPI writer. Opening a projected `.pnid.toml` in the Drawing window loads it as a one-way
snapshot: edits change that snapshot, never the design model, and the window says so when
the document carries the design-engine marker. Editor reconciliation is a later tranche.

`azoth-pnid`'s set layer reads `set.toml`, checks connector pairs, single-sheet tags, line
numbers and `X OF Y` numbering (`SET-01` to `SET-06`), renders every sheet and exports the
set as one DEXPI Plant model with one combined Diagram. The DeepSeek Harness app exposes
the same design engine through the `azoth_pid` tool (including `seed`, `review`, `signoff`
and `gold`); the `azoth_plant` tool covers the knowledge graph, mass balance and boiler
audit described on the [plant data](./plant-data.md) page.

## Doors

`azoth pnid` has `catalogue`, `check`, `drawing`, `edit`, `export`, `import`, `render`,
`reconcile` and `set` (`check`, `render`, `export`), plus the
first-cut door: `from-flowsheet` places one ISO symbol per palette unit at the flowsheet's
layout, tags it and connects the lines; `render` writes the projection as SVG; `reconcile`
compares the drawing's tags and line numbers with the flowsheet.
`azoth serve --pnid` exposes the same session at `POST /pnid`, and the wasm `PnidEditor`
exposes it to the Drawing window. A served page uses the HTTP door; an unserved page loads
the wasm module. The editor is deliberately not a second surface: all three answer with the
same envelope, the same projection and the same writers.

The first cut is equipment, boundaries and lines: instruments, controls and sizes are the
draughtsman's additions. The native `export --format dexpi` is the P&ID's own Plant/Diagram
package; until its semantic validation is closed, the issued exchange is the flowsheet's
`azoth dexpi export --profile plant`, and the drawing checker holds the native export as an
open item rather than shipping it as valid.

*Enforcement: check — `tools/gen_pnid_symbols.py --check` and `tools/check_pnid_manifest.py` hold the symbol table and manifest to the vendored bytes; `crates/azoth-pnid/tests/` compares the symbols, sheet, layout, commands, issues, DEXPI inventory, Proteus import and DXF entities against the committed OpenPnID captures, and validates both exports with `xmllint` against the pinned XSD; `python/tests/test_pnid_export.py` loads the exported DEXPI with pyDEXPI; and `tools/gen_ui_fixtures.py --check` holds the Drawing window's fixtures to the CLI.*
