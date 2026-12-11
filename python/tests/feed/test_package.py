"""The package check refuses an unregistered, unbanded or unvalidated folder."""

from __future__ import annotations

import json
from pathlib import Path

from azoth.feed import package
from azoth.feed import toml as toml_writer

SHEET = """# A calculation

Sheet 1, revision A.

## Calculation and purpose

The purpose.

## Method and source

The method.

## Inputs

| Input | Value | Unit | Source |
|---|---|---|---|

## Outputs

| Output | Value | Unit |
|---|---|---|

## Checks

- no warnings

## Provenance

- spec: `specs/calcs/x.toml`

## Reproduce

```bash
python -m azoth.harness run x --inputs-json '{}'
```

## Limits

Screening.
"""


def _fixture(root: Path) -> None:
    package.init(root, case="AZ-TEST", revision="A")
    (root / "report" / "REPORT.md").write_text("# Report\n\nThe answer.\n", encoding="utf-8")
    (root / "calculations" / "CALC-001.md").write_text(SHEET, encoding="utf-8")
    (root / "calculations" / "CALC-001.record.json").write_text(
        json.dumps({"record": {"record_sha256": "abc"}}), encoding="utf-8"
    )
    (root / "drawings" / "DWG-001.xml").write_text("<Model/>", encoding="utf-8")
    (root / "drawings" / "DWG-001.svg").write_text("<svg/>", encoding="utf-8")
    (root / "drawings" / "DWG-001.dxf").write_text("AC1015\nEOF\n", encoding="utf-8")
    (root / "drawings" / "DWG-001.validation.json").write_text(
        json.dumps({"ok": True}), encoding="utf-8"
    )
    economics = {
        "schema": "azoth.feed-economics/1",
        "capex": {"central": 1.0, "low": 0.7, "high": 1.5},
        "opex": {"central": 1.0, "low": 0.8, "high": 1.2},
        "levelised": {"central": 1.0, "low": 0.7, "high": 1.5},
        "headline_gate": {"status": "clear"},
    }
    (root / "economics" / "economics.toml").write_text(
        toml_writer.dumps(economics), encoding="utf-8"
    )
    (root / "risks" / "risk_register.toml").write_text(
        toml_writer.dumps({"schema": "azoth.feed-risk/1", "risk": []}), encoding="utf-8"
    )
    manifest = {
        "schema": package.SCHEMA,
        "case": "AZ-TEST",
        "revision": "A",
        "status": "draft",
        "document": [
            {
                "path": "report/REPORT.md",
                "role": "report",
                "revision": "A",
                "sha256": package.sha256(root / "report" / "REPORT.md"),
            }
        ],
        "calculation": [
            {
                "id": "CALC-001",
                "sheet": "calculations/CALC-001.md",
                "record": "calculations/CALC-001.record.json",
            }
        ],
        "drawing": [
            {
                "number": "DWG-001",
                "revision": "A",
                "dexpi": "drawings/DWG-001.xml",
                "validation": "drawings/DWG-001.validation.json",
                "svg": "drawings/DWG-001.svg",
                "dxf": "drawings/DWG-001.dxf",
                "dexpi_profile": "plant",
                "checked_by": "azoth-drawing-checker",
            }
        ],
    }
    (root / "manifest.toml").write_text(toml_writer.dumps(manifest), encoding="utf-8")


def test_a_complete_package_passes_and_seals(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    result = package.check(root)
    assert result["ok"], result["findings"]
    sealed = package.seal(root)
    assert sealed["ok"], sealed["findings"]
    assert (root / "SHA256SUMS").is_file()
    assert 'status = "issued"' in (root / "manifest.toml").read_text(encoding="utf-8")


def test_a_tampered_report_fails_the_hash(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    (root / "report" / "REPORT.md").write_text("# A different report\n", encoding="utf-8")
    result = package.check(root)
    assert not result["ok"]
    assert any("hash does not match" in finding for finding in result["findings"])


def test_an_unlisted_file_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    (root / "drawings" / "extra.svg").write_text("<svg/>", encoding="utf-8")
    result = package.check(root)
    assert not result["ok"]
    assert any("not listed" in finding for finding in result["findings"])


def test_an_unvalidated_drawing_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    (root / "drawings" / "DWG-001.validation.json").write_text(
        json.dumps({"ok": False}), encoding="utf-8"
    )
    result = package.check(root)
    assert not result["ok"]
    assert any("validation did not pass" in finding for finding in result["findings"])


def test_a_blocked_economics_gate_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    economics = {
        "capex": {"central": 1.0, "low": 0.7, "high": 1.5},
        "opex": {"central": 1.0, "low": 0.8, "high": 1.2},
        "levelised": {"central": 1.0, "low": 0.7, "high": 1.5},
        "headline_gate": {"status": "blocked", "blocking": ["BASE-01"]},
    }
    (root / "economics" / "economics.toml").write_text(
        toml_writer.dumps(economics), encoding="utf-8"
    )
    result = package.check(root)
    assert not result["ok"]
    assert any("gate is blocked" in finding for finding in result["findings"])
