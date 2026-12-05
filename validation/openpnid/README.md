# OpenPnID captures

The P&ID editor is ported from [OpenPnID](https://github.com/DravenYe/OpenPnID),
pinned at `4dd152a4121948a25197cc0f0e1e157e7e2232b6` (2026-11-27). The
checkout is not vendored and CI never runs it: the committed captures below are
what the Rust tests read, exactly as `validation/neqsim/` holds the NeqSim
answers.

## Getting the oracle

```bash
git clone https://github.com/DravenYe/OpenPnID /tmp/openpnid-check
git -C /tmp/openpnid-check checkout 4dd152a4121948a25197cc0f0e1e157e7e2232b6
python3 -m venv --system-site-packages /tmp/openpnid-venv
/tmp/openpnid-venv/bin/pip install -r /tmp/openpnid-check/requirements.txt
PYTHONPATH=/tmp/openpnid-check /tmp/openpnid-venv/bin/python \
    validation/openpnid/probe_pnid.py --all
```

`--root` or `OPENPNID_ROOT` names a checkout elsewhere. The probe imports only
OpenPnID's own modules; the Flask application is not started. The DXF section
needs `ezdxf==1.4.2` from OpenPnID's pinned requirements; `--all` includes it.
The individual sections are `--symbols`, `--sheets`, `--commands`, `--dexpi`,
`--frame`, `--marks`, `--instruments`, `--issues`, `--lineage`, `--proteus` and
`--dxf`.

## What is captured

- `symbols.json` — every symbol file: key, shape, DEXPI class, kind, RDL,
  ISO registration number, tag letter, label, role, datasheet, ports, geometry
  (polyline, circle, arc, text), bbox, source and a geometry hash.
- `tag_letters.toml` — `tags.family`'s letters per DEXPI class, vendored at
  `crates/azoth-pnid/data/openpnid/tag_letters.toml`; the Rust port looks the
  answer up rather than carrying OpenPnID's class-lineage model.
- `sheet_<name>.json` — the native document, every item with absolute nozzles
  and transformed bounds, every pipe with its endpoints and routed centre line,
  the routing obstacles, and the connectivity issues. Sheets: `blank`, `place`,
  `rotate_mirror`, `connect`, `insert`, `branch`, `route`, `flow`.
- `sheet_flow.json` additionally records `flow.infer`, `flow.against_flow`,
  `flow.backwards` and the `align_to_flow` result before and after.
- `commands.json` — each edit command's before/after document and its outcome:
  place, move, move_many, rotate, mirror, delete, delete_many, duplicate, tag
  refusal, update_item, update_pipe, batch, nozzle add/remove, insert-on-pipe,
  branch, set-route, reverse, align-flow, pull-in and title block.
- `dexpi/sheet_connect.xml` and `dexpi_report.json` — the DEXPI 2.0.1 export
  and its written/dropped/stand-in report.
- `sheet_frame.json` — `sheet.primitives` for A0–A4 and A3 with two revisions,
  with `zone_of` samples. Title-block dates are pinned to 1970-01-01.
- `sheet_marks.json` — a crossing-line sheet with the jump arcs, pipe marks,
  label spots, line-number lettering, valve bubbles, signal lines and boxes.
- `sheet_instruments.json` — a connected, instrumented sheet: items, ports,
  pipes, bubbles, signals, trips, notes, actuations, off-page references and
  every layout scene the renderers share.
- `commands_instruments.json` — before/after for add/update bubble, add signal,
  add/update trip, add/update note, actuate, add-nozzle-at and bubble batch.
- `issues_all.json` — a drawing for every issue kind (`KINDS` list included).
- `lineage.json`, `operated_valves.toml`, `sensing_locations.toml` — the DEXPI
  `OperatedValve` and `SensingLocation` lineage per symbol class.
- `dexpi/sheet_instruments.xml` and `dexpi_instruments_report.json` — the rich
  export with instruments, signals, notes, actuations, off-page, insulation and
  slope.
- `proteus/sheet_instruments.xml` and `proteus/import.json` — the rich sheet as
  Proteus XML and what OpenPnID's importer makes of it.
- `dxf_signatures.json` — the ezdxf document's layers, blocks, entities and
  header as deterministic records; handles and timestamps removed.

`persistent_id` is a fresh UUID minted on every run and is removed from the
captures; `persistent_context` is kept. All coordinates are millimetres, Y up,
sheet origin bottom-left.

## Provenance note

The pinned `openpnid/symbols/README.md` says 29 CC BY 4.0 / 93 ISO-redrawn / 20
in-house. The per-file `source` fields say 23 CC BY 4.0 (22 C01 + 1 C02) / 93
ISO-redrawn (the exact `make_iso_symbols.TABLE` set) / 27 other, including one
annotation with no `source` field. The per-file record travels with the data;
the aggregate is stale. azoth distributes the whole symbol set under
AGPL-3.0-only and attributes DEXPI e.V. for the 23 files whose own `source`
says CC BY 4.0; see `NOTICE` and `databank/openpnid/manifest.toml`.
