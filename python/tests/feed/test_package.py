"""The package check refuses an unregistered, unbanded or unvalidated folder."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from azoth.feed import cli, package
from azoth.feed import toml as toml_writer
from azoth.feed import workspaces as workspace_registry

ROOT = Path(__file__).resolve().parents[3]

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
    (root / "report" / "report.md").write_text("# Report\n\nThe answer.\n", encoding="utf-8")
    (root / "calculations" / "CALC-001.md").write_text(SHEET, encoding="utf-8")
    (root / "calculations" / "CALC-001.record.json").write_text(
        json.dumps({"record": {"record_sha256": "abc"}}), encoding="utf-8"
    )
    (root / "drawings" / "DWG-001.pnid.toml").write_text(
        'schema = "azoth.pnid/1"\n', encoding="utf-8"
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
                "path": "report/report.md",
                "role": "report",
                "revision": "A",
                "sha256": package.sha256(root / "report" / "report.md"),
            }
        ],
        "calculation": [
            {
                "id": "CALC-001",
                "sheet": "calculations/CALC-001.md",
                "record": "calculations/CALC-001.record.json",
                "checked_by": "azoth-calculation-checker",
                "contract": "C2",
            }
        ],
        "drawing": [
            {
                "number": "DWG-001",
                "revision": "A",
                "source": "drawings/DWG-001.pnid.toml",
                "dexpi": "drawings/DWG-001.xml",
                "validation": "drawings/DWG-001.validation.json",
                "svg": "drawings/DWG-001.svg",
                "dxf": "drawings/DWG-001.dxf",
                "dexpi_profile": "plant",
                "checked_by": "azoth-drawing-checker",
                "contract": "C1",
            }
        ],
        "signoff": [
            {
                "contract": "C1",
                "artefact": "drawings/DWG-001",
                "producer": "azoth-lead-draughting",
                "checker": "azoth-drawing-checker",
                "verdict": "pass",
                "evidence": "drawings/DWG-001.validation.json",
            },
            {
                "contract": "C2",
                "artefact": "calculations/CALC-001",
                "producer": "azoth-lead-process",
                "checker": "azoth-calculation-checker",
                "verdict": "pass",
                "evidence": "calculations/CALC-001.record.json",
            },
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
    (root / "report" / "report.md").write_text("# A different report\n", encoding="utf-8")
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


def _workspace_rows() -> dict[str, dict[str, Any]]:
    return workspace_registry.load(ROOT / "agents" / "deepseek" / "workspaces.toml")


def _manifest(root: Path) -> dict[str, Any]:
    import tomllib

    return tomllib.loads((root / "manifest.toml").read_text(encoding="utf-8"))


def _write_manifest(root: Path, manifest: dict[str, Any]) -> None:
    (root / "manifest.toml").write_text(toml_writer.dumps(manifest), encoding="utf-8")


def test_a_complete_package_passes_the_workspace_registry(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    result = package.check(root, workspaces=_workspace_rows())
    assert result["ok"], result["findings"]


def test_a_drawing_path_outside_its_workspace_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    manifest = _manifest(root)
    manifest["drawing"][0]["svg"] = "calculations/DWG-001.svg"
    _write_manifest(root, manifest)
    result = package.check(root, workspaces=_workspace_rows())
    assert not result["ok"]
    assert any("not under drawings/" in finding for finding in result["findings"])


def test_a_producer_signing_its_own_row_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    manifest = _manifest(root)
    manifest["signoff"][0]["checker"] = "azoth-lead-draughting"
    _write_manifest(root, manifest)
    result = package.check(root, workspaces=_workspace_rows())
    assert not result["ok"]
    assert any("signs its own artefact" in finding for finding in result["findings"])


def test_a_contract_without_a_signoff_fails(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    manifest = _manifest(root)
    manifest["signoff"] = []
    _write_manifest(root, manifest)
    result = package.check(root, workspaces=_workspace_rows())
    assert not result["ok"]
    assert any("no sign-off" in finding for finding in result["findings"])


def test_the_cli_package_check_accepts_the_workspace_registry(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    code = cli.main(
        [
            "package",
            "check",
            str(root),
            "--workspaces",
            str(ROOT / "agents" / "deepseek" / "workspaces.toml"),
            "--json",
        ]
    )
    assert code == 0


def test_the_cli_package_seal_accepts_the_workspace_registry(tmp_path: Path) -> None:
    root = tmp_path / "pkg"
    _fixture(root)
    code = cli.main(
        [
            "package",
            "seal",
            str(root),
            "--workspaces",
            str(ROOT / "agents" / "deepseek" / "workspaces.toml"),
            "--json",
        ]
    )
    assert code == 0
