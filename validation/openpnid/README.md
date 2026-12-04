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
PYTHONPATH=/tmp/openpnid-check python validation/openpnid/probe_pnid.py --all
```

`--root` or `OPENPNID_ROOT` names a checkout elsewhere. The probe imports only
OpenPnID's own modules; the Flask application is not started.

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
