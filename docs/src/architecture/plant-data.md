# Plant data

`azoth.plant_data` is the historian and drawing-data layer: a P&ID knowledge graph, a
historian mass-balance reconciliation and a boiler energy-efficiency audit. The canonical
data is TOML in every case; CSV, XLSX, SQLite, charts and HTML are derived outputs.

The mass-balance and boiler methods are **application extensions**, not NeqSim ports and
not registered azoth calculations. Every result and run record carries a `provenance`
block saying so, naming its method references and the registered calculations it uses
(`eos.water_phase` and `eos.iapws_saturation_pressure`). See the
[provenance review](./provenance-review-198-200.md) for the findings and the extension
register.

## Why TOML

The model, the graph, the results and the run record are read by people and by tools. A
missing optional value is an absent TOML key rather than a null, and readers fill the
optional keys when they load the document. A derived index (`graph.sqlite`, `results.xlsx`,
reports) can always be rebuilt from its TOML source.

## Knowledge graph

`python -m azoth.plant_data.kg` turns P&ID sheets into a typed graph:

- `from-native` reads a native `.pnid.toml` or a set `set.toml` directly: equipment,
  components, balloons, pipes, off-page connectors, signal connectors, trips and
  actuations. Paired connectors route flow and signals across sheets; interlocks route as
  trips; legend sheets are skipped.
- `build` reads TOML page extractions (`extract/page_NN.toml`) written from a visual
  reading.
- The graph merges reconciled tags, expands lines into pipe segments, infers control loops
  from ISA-5.1 tags and signals, derives equipment-to-equipment `FEEDS` edges and reports
  QA findings. PFD flow does not shadow P&ID detail.
- `graph.toml` is canonical; `graph.sqlite` is a derived query index with equipment,
  equipment-flow, instrument, loop and signal views. `query` serves traversal and SQL;
  `eval` scores a graph against a gold TOML annotation written by
  `azoth.pnid.design gold`.
- PDF probing, rendering and OCR are optional (`pid-kg-pdf`, `pid-kg-ocr`). OCR only
  produces hints; it never writes the graph. There is no upstream DEXPI writer in the
  package: DEXPI exchange remains the native `azoth pnid` / `azoth dexpi` path.

## Mass balance

`python -m azoth.plant_data` reconciles historian data against a graph or a hand-written
`topology.toml`:

- `streams` lists the material streams and level instruments in a graph or topology.
- `draft` builds a model that asks for what it cannot know (geometry, density relations,
  meter accuracy, baseline, envelopes) as `TODO` items; `check` refuses to run until they
  are resolved.
- `run` reconstructs long or wide historian data on a regular grid, respects bad-quality
  breaks, closes the balances in a normal-operation baseline, reconciles flows by weighted
  least squares against stated meter accuracies, detects changes, compares hypotheses by
  likelihood ratio and distinguishes a meter bias from a real loss where valve and utility
  evidence allows. The statistical method is an application extension (Crowe 1986;
  Narasimhan and Jordache 2000; Narasimhan and Mah 1987), not a NeqSim port; density
  relations refuse missing parameters and out-of-domain inputs.
- `results.toml` is canonical (`supporting_files/results.toml`); the HTML report, Markdown,
  XLSX workbook, CSV tables and charts are derived. `note` appends an engineer's note and
  re-renders the report. Unit conversion uses azoth's unit registry and water density uses
  azoth IF97 phase properties.

## Boiler audit

`python -m azoth.plant_data boiler EXPORT --config CONFIG --out OUT` audits a boiler and
economizer historian export against a reviewed TOML configuration:

- direct efficiency on the gross and net-delivery boundaries, with steam and water
  states from the registered `eos.water_phase` and `eos.iapws_saturation_pressure`
  calculations (IAPWS-IF97); the efficiency and loss method itself is an application
  extension, not a NeqSim port;
- matched-load normal references from the healthy baseline and evidence screens for excess
  air, economizer recovery loss, condensate loss, blowdown and gas-meter bias;
- findings written as CSV with interval evidence, and a canonical `run_record.toml` with
  the input checksum, configuration and summary; the HTML report is derived;
- `python -m azoth.plant_data.boiler simulate` writes a seeded synthetic export with
  separate truth files using the vendored HistorianSim measurement primitives. Truth is
  never an audit input.

## Agents and provenance

The DeepSeek Harness app exposes the same code through the `azoth_plant` tool and the
`azoth_pid` `seed`, `review`, `signoff` and `gold` actions. The plant-data skills live
under `skills/plant-data/`. Adapted upstream code is recorded file by file in
`databank/plantdata/manifest.toml`; reference projects and datasets reviewed but not
vendored are listed there and in `NOTICE`.

*Enforcement: check — `tools/check_plantdata_manifest.py` holds the adapted tree and NOTICE to the upstream pins and hashes; `python/tests/plant_data/` exercises the knowledge graph, native round trip and gold score, mass balance and report, boiler analysis and simulation, bridges and CLI; `python/tests/pnid_design/test_seed.py`, `test_pnid_review.py` and `test_gold.py` cover the design-engine flowsheet seed, visual review/sign-off and gold writer.*
