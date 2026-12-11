"""Calculation sheets from harness run records: markdown, notebook, reproduction.

A sheet is not a write-up typed after the answer. It is rendered from the record the
calculation actually wrote: the id, the inputs, the result, the warnings and the provenance.
The notebook re-runs the record and asserts the outputs match; a sheet that has never run is
not a checkable deliverable.
"""

from __future__ import annotations

import base64
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from azoth.harness.catalogue import spec as load_spec

SCHEMA = "azoth.calc-sheet/1"
TOLERANCE = 1.0e-9


@dataclass(frozen=True)
class SheetPaths:
    """The three files one calculation sheet owns."""

    sheet: Path
    notebook: Path
    record: Path


def _spec(record: dict[str, Any]) -> dict[str, Any]:
    try:
        envelope = load_spec(str(record["id"]))
        spec = envelope.get("spec")
        return spec if isinstance(spec, dict) else envelope
    except Exception:
        return {"id": record.get("id"), "name": record.get("id")}


def _inputs_table(record: dict[str, Any], spec: dict[str, Any]) -> list[str]:
    sources = record.get("sources") or {}
    declared = spec.get("inputs") or {}
    lines = ["| Input | Value | Unit | Source |", "|---|---|---|---|"]
    for name, value in (record.get("inputs") or {}).items():
        unit = (declared.get(name) or {}).get("unit", "")
        source = sources.get(name, "(caller)")
        lines.append(f"| `{name}` | {value!r} | {unit} | {source} |")
    return lines


def _outputs_table(record: dict[str, Any], spec: dict[str, Any]) -> list[str]:
    declared = spec.get("outputs") or {}
    lines = ["| Output | Value | Unit |", "|---|---|---|"]
    result = record.get("result") or {}
    for name, value in result.items():
        if name in {"provenance", "warnings"}:
            continue
        unit = (declared.get(name) or {}).get("unit", "")
        if isinstance(value, dict) and "magnitude" in value:
            lines.append(f"| `{name}` | {value['magnitude']!r} | {value.get('unit', unit)} |")
        elif isinstance(value, (int, float)) and not isinstance(value, bool):
            lines.append(f"| `{name}` | {value!r} | {unit} |")
        else:
            lines.append(f"| `{name}` | `{json.dumps(value, default=str)}` | {unit} |")
    return lines


def render_markdown(record: dict[str, Any], *, sheet_no: str = "1", revision: str = "A") -> str:
    """The readable sheet, with the sections the checker holds."""
    spec = _spec(record)
    provenance = (record.get("result") or {}).get("provenance") or {}
    warnings = (record.get("result") or {}).get("warnings") or []
    lines = [
        f"# {spec.get('name', record.get('id'))}",
        "",
        f"Sheet {sheet_no}, revision {revision}. Calculation `{record.get('id')}`. "
        f"Prepared by (producer); checked by (independent checker).",
        "",
        "## Calculation and purpose",
        "",
        f"{spec.get('summary', spec.get('name', ''))}",
        "",
        "## Method and source",
        "",
    ]
    for assumption in spec.get("assumptions") or []:
        lines.append(f"- {assumption}")
    source = spec.get("source")
    if isinstance(source, dict):
        source = source.get("standard") or source.get("description") or json.dumps(source)
    if source:
        lines += ["", f"Source: {source}."]
    references = spec.get("references") or []
    if references:
        lines += ["", "References:"] + [f"- {reference}" for reference in references]
    lines += ["", "## Inputs", "", *_inputs_table(record, spec)]
    lines += ["", "## Outputs", "", *_outputs_table(record, spec)]
    lines += ["", "## Checks", ""]
    if warnings:
        for warning in warnings:
            lines.append(f"- warning: `{json.dumps(warning, default=str)}`")
    else:
        lines.append("- no warnings")
    for key in ("converged", "clean", "skipped_checks", "warning_codes"):
        if key in provenance:
            lines.append(f"- provenance `{key}`: `{json.dumps(provenance[key], default=str)}`")
    lines += [
        "",
        "## Provenance",
        "",
        f"- spec: `{provenance.get('spec_path', '(not stated)')}` "
        f"sha256 `{provenance.get('spec_sha256', '(not stated)')}`",
        f"- backend: `{record.get('backend', '(not stated)')}`",
        f"- verification: `{provenance.get('verification', '(not stated)')}`",
        f"- record sha256: `{(record.get('record') or {}).get('record_sha256', '(not stated)')}`",
        "",
        "## Reproduce",
        "",
        "```bash",
        f"python -m azoth.harness run {record.get('id')} --inputs-json "
        f"'{json.dumps(record.get('inputs') or {}, sort_keys=True)}'",
        "```",
        "",
        "Or execute the notebook beside this sheet; it re-runs the record and asserts the "
        "outputs match.",
        "",
        "## Limits",
        "",
        f"This is a `{provenance.get('verification', 'unverified')}` result. It does not "
        "establish what the source does not cover; see the assumptions above.",
        "",
    ]
    return "\n".join(lines)


def _notebook(record: dict[str, Any]) -> dict[str, Any]:
    payload = base64.b64encode(
        json.dumps(record, sort_keys=True, default=str).encode("utf-8")
    ).decode("ascii")
    title = f"Calculation sheet: {record.get('id')}"
    reproduction = f'''
import base64, json, math
RECORD = json.loads(base64.b64decode("{payload}").decode("utf-8"))
from azoth.harness.api import run
result = run(RECORD["id"], RECORD["inputs"])
print(result["backend"])
'''
    compare = """
def numbers(value, prefix=""):
    if isinstance(value, dict):
        if "magnitude" in value and "unit" in value:
            yield prefix, float(value["magnitude"])
        else:
            for key, item in value.items():
                if key in {"provenance", "warnings"}:
                    continue
                yield from numbers(item, f"{prefix}.{key}" if prefix else key)
    elif isinstance(value, list):
        for index, item in enumerate(value):
            yield from numbers(item, f"{prefix}[{index}]")
    elif isinstance(value, bool):
        yield prefix, value
    elif isinstance(value, (int, float)):
        yield prefix, float(value)

recorded = dict(numbers(RECORD["result"]))
replayed = dict(numbers(result["result"]))
assert set(recorded) == set(replayed), (set(recorded) ^ set(replayed))
for key, want in recorded.items():
    got = replayed[key]
    scale = max(abs(want), abs(got), 1.0)
    assert abs(got - want) <= 1e-9 * scale, (key, want, got)
print("replayed", len(recorded), "outputs")
print("warnings", result["result"].get("warnings"))
print("provenance", result["result"].get("provenance"))
"""
    return {
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": {"kernelspec": {"name": "python3", "display_name": "Python 3"}},
        "cells": [
            {"id": "title", "cell_type": "markdown", "metadata": {}, "source": title},
            {
                "id": "replay",
                "cell_type": "code",
                "execution_count": None,
                "metadata": {},
                "outputs": [],
                "source": reproduction,
            },
            {
                "id": "compare",
                "cell_type": "code",
                "execution_count": None,
                "metadata": {},
                "outputs": [],
                "source": compare,
            },
            {
                "id": "note",
                "cell_type": "markdown",
                "metadata": {},
                "source": (
                    "The record is embedded above. The second cell re-runs it through the "
                    "same harness boundary and the third asserts every numeric output within "
                    "a relative 1e-9; a change in the kernel or the data fails the sheet."
                ),
            },
        ],
    }


def write_sheet(
    record: dict[str, Any],
    out_dir: Path,
    *,
    name: str | None = None,
    sheet_no: str = "1",
    revision: str = "A",
) -> SheetPaths:
    """Write one sheet, its notebook and the record it was rendered from."""
    out_dir.mkdir(parents=True, exist_ok=True)
    stem = name or str(record.get("id", "calculation")).replace(".", "-")
    sheet = out_dir / f"{stem}.md"
    notebook = out_dir / f"{stem}.ipynb"
    record_path = out_dir / f"{stem}.record.json"
    sheet.write_text(
        render_markdown(record, sheet_no=sheet_no, revision=revision), encoding="utf-8"
    )
    notebook.write_text(json.dumps(_notebook(record), indent=2), encoding="utf-8")
    record_path.write_text(json.dumps(record, indent=2, default=str), encoding="utf-8")
    return SheetPaths(sheet=sheet, notebook=notebook, record=record_path)


def write_from_records(records: Path, out_dir: Path) -> list[SheetPaths]:
    """Render every `*.json` run record in a directory."""
    paths: list[SheetPaths] = []
    for index, path in enumerate(sorted(records.glob("*.json")), start=1):
        record = json.loads(path.read_text(encoding="utf-8"))
        paths.append(write_sheet(record, out_dir, sheet_no=str(index)))
    return paths


def execute_notebook(path: Path) -> None:
    """Execute a sheet notebook; a mismatch raises."""
    import nbformat
    from nbclient import NotebookClient

    notebook = nbformat.read(path, as_version=4)  # type: ignore[no-untyped-call]
    client = NotebookClient(notebook, timeout=300, kernel_name="python3", allow_errors=False)
    client.execute()
