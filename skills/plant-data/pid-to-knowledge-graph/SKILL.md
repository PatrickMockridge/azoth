# P&ID to knowledge graph

Read P&ID sheets into a typed process knowledge graph in TOML, with a derived SQLite
query index, control loops, QA findings, a compact summary and a gold-file score.
USE WHEN: P&ID sheets or native azoth drawings must become searchable equipment, line,
instrument, loop and signal data, or a graph must be queried, checked or scored.

This is an `advisory` skill: it reads drawings and reports what they say. It does not
assign design values or certify a drawing.

## When to Use

Use this skill when a plant's P&ID information is needed as data: tracing equipment flow
across sheets, finding instruments and control loops, checking an extraction against QA
rules, or scoring a drawing-to-graph round trip. For a native azoth drawing or set, the
`from-native` path needs no PDF or vision model.

## Inputs

- Native drawings: a `.pnid.toml` sheet or a set directory with `set.toml`.
- Or a work folder with `manifest.toml` and `extract/page_NN.toml` page extractions
  (`PageExtraction` TOML). For PDFs, `probe`, `render`, `hints` and `crop` prepare the
  work folder; `pypdfium2` and Pillow are needed for render, and RapidOCR is optional
  for text hints.
- A gold TOML annotation for evaluation, usually written from the design model with
  `python -m azoth.pnid.design gold model.design.toml -o gold.toml`.

## Outputs

- `graph.toml`: the canonical knowledge graph (nodes, edges, plant, stats, issues).
- `graph.sqlite`: derived query index with `equipment`, `equipment_flow`, `instruments`,
  `loops`, `signals` and `flow_edges` views.
- `summary.md`: compact equipment-flow, instrument and loop summary.
- `qa_report.md`: QA findings by severity.
- An evaluation result (tag precision/recall, equipment flow, instrument placement, loop
  recall and member overlap).

## How a calculation runs

No azoth calculation runs. The knowledge-graph commands are:

```bash
python -m azoth.plant_data.kg from-native drawings/set/set.toml --out kg
python -m azoth.plant_data.kg build work --out kg --plant-name "Unit 3"
python -m azoth.plant_data.kg query kg stats --json
python -m azoth.plant_data.kg query kg downstream TK-100 --equipment --json
python -m azoth.plant_data.kg query kg loops
python -m azoth.plant_data.kg query kg sql "SELECT tag, measures_label FROM instruments"
python -m azoth.plant_data.kg eval kg gold.toml --json
python -m azoth.plant_data.kg probe drawing.pdf --work work
python -m azoth.plant_data.kg render work --pages 1-3
python -m azoth.plant_data.kg hints work --no-ocr
```

For a small drawing the work flow is: `from-native` the native sheet or set, run
`query` to inspect what was read, then `eval` against a gold file when one exists. Fix
extraction TOML or the native drawing and rebuild; never edit `graph.toml` by hand as a
second source. In the DeepSeek Harness app the same tools are `azoth_plant` actions
`kg-build`, `kg-native`, `kg-query` and `kg-eval`.

The graph merges tags across sheets, pairs off-page connectors and signal connectors,
expands lines into pipe segments, builds control loops from ISA-5.1 tags and signals, and
routes interlocks as trips. PFD flow does not shadow P&ID detail. Page extractions are
TOML only; the package has no upstream DEXPI writer and reads azoth native documents
directly.

## Python usage pattern

```python
from pathlib import Path
from azoth.plant_data.kg.build import build_graph, load_extractions
from azoth.plant_data.kg.native import native_pages
from azoth.plant_data.kg.store import Graph
from azoth.plant_data.kg.summary import write_summary

pages = native_pages("drawings/sheet.pnid.toml")
kg = build_graph(pages, "unit-3", "Unit 3", "drawings/sheet.pnid.toml")
graph = Graph(kg)
print(write_summary(kg))
```

## The keycard

Not applicable. The skill reads drawings and returns graph data; it runs no thermodynamic
calculation.

## Validation checklist

- [ ] `from-native` or `build` reports no error-severity issue; warnings are read in
      `qa_report.md` and either fixed or accepted.
- [ ] Off-page connectors pair one-to-one across the drawing numbers they name; unmatched
      flags are reported, not guessed.
- [ ] Instruments with a process location are placed by `MEASURES`; unplaced instruments
      are visible in `query` and `eval`.
- [ ] Control loops contain their sensor, controller, final element and relays; interlocks
      are trips, not ordinary control loops.
- [ ] Reused tags across sheets are kept apart when they measure different equipment and
      merged when they describe the same item.
- [ ] `graph.sqlite` is rebuilt from `graph.toml`; it is never hand-edited.
- [ ] When a gold file is supplied, the score is reported with its scope and misses.
- [ ] PDF/OCR hints were treated as hints only; nothing enters the graph without an
      extraction or native item.

## Common mistakes

| Symptom | Cause | Fix |
|---|---|---|
| A signal endpoint is unresolved | A native signal points at a connector or item with no local tag | Pair the connector through `set.toml` or fix the drawing reference |
| An interlock appears as an instrument | The source drawing has an interlock bubble the reader skipped | Route it as a trip; do not add it as a control instrument |
| Flow crosses sheets in the wrong direction | Off-page connectors have a wrong drawing or connector number | Fix `ref_drawing`/`ref_connector`; check the unmatched report |
| A JSON extraction file is ignored | The canonical extraction format is TOML | Convert it to `page_NN.toml` with the `PageExtraction` model |
| `kg-query` returns no rows | The query index is stale | Rebuild the graph; `graph.sqlite` is derived from `graph.toml` |
| OCR text changes the graph | OCR hints are advisory only | Never insert hints as nodes; use them to check extraction coverage |

## Limitations

The graph reflects the drawing and extraction supplied. It is not a substitute for an
engineering review of line connectivity, control narrative or safety interlocks. Native
reading maps the DEXPI classes azoth emits; unknown classes fall back to `other` and
should be reviewed. PDF page classification, rendering and OCR are optional capabilities:
without them use native drawings or extract pages yourself. The graph is not a DEXPI
writer; DEXPI exchange remains the native `azoth pnid` and `azoth dexpi` path.

## Related Azoth functionality

`azoth-pid-generation` designs and projects the native sheet that `from-native` reads
back. `azoth-mass-balance` consumes `graph.toml` to extract streams and draft a balance
model. `azoth-drawing-check` checks the drawing itself. `azoth-dexpi-exchange` covers
DEXPI validation and import.

## References

- ISA-5.1 tag parsing is shared with the P&ID design engine.
- PID-to-Knowledge-Graph (MIT, commit `97e27f66ec3a4cfc62e5415b4b36d92ccb7d5b78`),
  adapted into `azoth.plant_data.kg` with TOML canonical data and a SQLite index.
- Optional PDF rendering through pypdfium2; optional OCR through RapidOCR.
