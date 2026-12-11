"""Calculation sheets re-run the record they were rendered from."""

from __future__ import annotations

from pathlib import Path

from azoth.feed.sheets import execute_notebook, render_markdown, write_sheet
from azoth.harness.api import run


def test_a_record_becomes_a_checkable_sheet(tmp_path: Path) -> None:
    record = run(
        "hydraulics.pump_power",
        {"rho": 998.0, "q": 0.01, "H": 30.0, "eta": 0.75},
    )
    assert record["record"]["record_sha256"]
    paths = write_sheet(record, tmp_path, name="CALC-001")
    text = paths.sheet.read_text(encoding="utf-8")
    for heading in (
        "## Calculation and purpose",
        "## Method and source",
        "## Inputs",
        "## Outputs",
        "## Checks",
        "## Provenance",
        "## Reproduce",
        "## Limits",
    ):
        assert heading in text
    assert "hydraulics.pump_power" in text
    assert paths.record.is_file()
    execute_notebook(paths.notebook)


def test_the_markdown_carries_the_spec_source() -> None:
    record = run("hydraulics.pump_power", {"rho": 998.0, "q": 0.01, "H": 30.0, "eta": 0.75})
    text = render_markdown(record)
    assert "NeqSim" in text
    assert "kg/m**3" in text
    assert "provenance" in text.lower()
