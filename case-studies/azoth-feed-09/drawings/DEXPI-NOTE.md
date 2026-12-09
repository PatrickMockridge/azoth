# DEXPI exchange — not issued with this package

**Status: not exercised. No DEXPI XML file is delivered, and none should be read as one.**

## What exists

`azoth.dexpi` is present and importable in this checkout: the module is
`python/src/azoth/dexpi.py`, a thin door onto the Rust `azoth-dexpi` crate, and it exposes
`export_process`, `export_plant`, `import_process`, `validate`, `view` and `schema_sha256`.
The palette it needs is present at `specs/unit_ops/` (column, heat_exchanger, machine, mixer,
reactor, separator, two_port, utility). The binding flowsheet `model/feed09.toml` already
carries a `[layout.inputs]`, `[layout.instances]` and `[layout.products]` block, so the export
can be asked for a drawing. The worked precedent is
`case-studies/azoth-feed-08/build/make_dexpi.py`, which this package's
`build/make_dexpi.py` is adapted from.

## Why it was not run

The data/reporting session could not run an interpreter: every `python` invocation is
refused by the planning guard (`External computation is refused: no plan with a chosen
path`), and approvals are disabled in the session, so no permit can be granted. The
export/validate/view round trip is therefore untested here.

Shipping an XML file that was never produced by the exporter — or one produced without its
validation report — would assert a DEXPI conformance that nobody checked. That is the one
thing the brief forbids, so the file is not shipped.

## How to produce it

From `case-studies/azoth-feed-09` with the repo venv:

```bash
python build/make_dexpi.py
```

The script reads `model/feed09.toml`, calls
`azoth.dexpi.export_process(..., drawing=True, allow_lossy_mappings=True, allow_unconverged=True,
with_azoth_extensions=True)`, writes `drawings/AZ-FEED-09-DEXPI-PFD-001.xml`, and writes
`AZ-FEED-09-DEXPI-PFD-001.report.json` with the export report, `dexpi.validate()` result, the
drawing bounds, the group count and `schema_sha256()`.

Expect the exporter to be opinionated: its refusals are the product. Two are likely and both
are legitimate findings for the HAZOP package rather than defects to route around:

1. **Palette coverage.** `feed09.toml` uses `unit_ops.absorption_column`, `component_splitter`
   and `flare`, which have no one-to-one entry in `specs/unit_ops` (the palette has
   `column`, `separator`, `utility`). That is what `allow_lossy_mappings=True` is for, and the
   export report will list each substitution.
2. **Declared boundaries.** The reformer furnace, the amine regeneration and the PSA are
   boundaries in this flowsheet (see the header comment in `model/feed09.toml`), so the
   exchange describes the topology and not a converged simulation. `allow_unconverged=True`
   and `with_azoth_extensions=True` exist for that case.

If the exporter refuses outright, the JSON refusal is the finding to record; do not hand-write
around it. Once the XML exists, `dexpi.view(xml, palette)` gives the drawing groups, and the
`case-studies/azoth-feed-08/build/render_dexpi.py` pattern turns them into SVG/PNG/PDF.

## What the package does carry instead

`drawings/AZ-FEED-09-BFD-001.{svg,png,pdf}` and `drawings/AZ-FEED-09-PFD-001.{svg,png,pdf}`
are matplotlib drawings built from the frozen equipment table and the HAZOP nodes. They are
schematics: they carry no ISO 15926 semantics and they are not a DEXPI exchange. The DEXPI
exchange remains an open item for the detail-design tranche, when the P&IDs exist and the
palette can be mapped unit by unit.
