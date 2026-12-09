#!/usr/bin/env python3
"""Export model/feed09.toml as a DEXPI 2.0 Process exchange with its drawing.

Adapted from case-studies/azoth-feed-08/build/make_dexpi.py. The flowsheet already
carries a [layout] block, so the export can be asked for a drawing.

This script was written but NOT executed in the AZ-FEED-09 data session: the planning
guard refuses an interpreter run (approvals are disabled), so the DEXPI toolchain was
never exercised here and no XML is committed. See drawings/DEXPI-NOTE.md. Run it from
case-studies/azoth-feed-09 with the repo venv:

    python build/make_dexpi.py

Writes drawings/AZ-FEED-09-DEXPI-PFD-001.xml and .report.json on success.
"""

from __future__ import annotations

import json
from pathlib import Path

import azoth.dexpi as dexpi

ROOT = Path(__file__).resolve().parents[1]
FLOWSHEET = ROOT / "model" / "feed09.toml"
PALETTE = ROOT.parent.parent / "specs" / "unit_ops"
OUT = ROOT / "drawings"
XML_PATH = OUT / "AZ-FEED-09-DEXPI-PFD-001.xml"
REPORT_PATH = OUT / "AZ-FEED-09-DEXPI-PFD-001.report.json"


def main():
    text = FLOWSHEET.read_text(encoding="utf-8")
    xml, export_report = dexpi.export_process(
        text,
        str(PALETTE),
        drawing=True,
        # feed09.toml is a HAZOP binding of the plant topology, not a converged run:
        # the amine and PSA units are boundaries and several units are palette-approximate,
        # so lossy mappings are allowed and convergence is not required.
        allow_lossy_mappings=True,
        allow_unconverged=True,
        with_azoth_extensions=True,
    )
    XML_PATH.write_text(xml, encoding="utf-8")

    validation = dexpi.validate(xml)
    view = dexpi.view(xml, str(PALETTE))
    drawing = view.get("drawing") or {}
    payload = {
        "case": "AZ-FEED-09",
        "flowsheet": "model/feed09.toml",
        "palette": str(PALETTE),
        "schema_sha256": dexpi.schema_sha256(),
        "export": export_report,
        "validation": validation,
        "bounds": drawing.get("bounds"),
        "group_count": len(drawing.get("groups") or []),
        "view_diagnostics": view.get("diagnostics"),
    }
    REPORT_PATH.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    print(json.dumps({"xml_bytes": len(xml), "validation": validation}, indent=2))


if __name__ == "__main__":
    main()
