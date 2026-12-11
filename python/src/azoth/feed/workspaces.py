"""Read the deliverable-workspace registry and hold a manifest path to it.

The registry is `agents/deepseek/workspaces.toml`; the launcher and the guard read the same
file. This module only validates the manifest side of the contract: a row that names a path
must name one its kind's workspace owns, with the workspace's naming rule, and a sign-off
must not be written by the producer.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path
from typing import Any

SCHEMA = "azoth.workspaces/1"


def load(path: Path) -> dict[str, dict[str, Any]]:
    """Read and normalise the registry; raise ValueError on an unusable document."""
    document = tomllib.loads(Path(path).read_text(encoding="utf-8"))
    if document.get("schema") != SCHEMA:
        raise ValueError(f"{path}: schema must be {SCHEMA}")
    table = document.get("workspace")
    if not isinstance(table, dict) or not table:
        raise ValueError(f"{path}: no [workspace.*] entries")
    rows: dict[str, dict[str, Any]] = {}
    for key, item in table.items():
        if not isinstance(item, dict):
            raise ValueError(f"{path}: workspace.{key} must be a table")
        rows[str(key)] = {
            "id": str(key),
            "root": str(item.get("root", "")),
            "kinds": [str(kind) for kind in item.get("kinds", [])],
            "stem": item.get("stem", False) is True,
            "naming": str(item["naming"]) if item.get("naming") is not None else None,
            "required": [str(value) for value in item.get("required", [])],
            "files": [str(value) for value in item.get("files", [])],
            "checker": str(item["checker"]) if item.get("checker") is not None else None,
            "produces": item.get("produces", True) is not False,
        }
    return rows


def for_kind(rows: dict[str, dict[str, Any]], kind: str) -> dict[str, Any] | None:
    return next((row for row in rows.values() if kind in row["kinds"]), None)


def for_path(rows: dict[str, dict[str, Any]], path: str) -> tuple[dict[str, Any] | None, str]:
    """Return the owning workspace and the path relative to it.

    A root-level workspace (the package) owns only its named files; a root-level path
    outside them belongs to no workspace.
    """
    relative = path
    for row in rows.values():
        if row["root"] == "" and relative in row["files"]:
            return row, relative
    best: dict[str, Any] | None = None
    for row in rows.values():
        root = row["root"]
        if root and relative.startswith(root) and (best is None or len(root) > len(best["root"])):
            best = row
    if best is None:
        return None, relative
    return best, relative[len(best["root"]) :]


def _naming_matches(row: dict[str, Any], name: str) -> bool:
    naming = row.get("naming")
    if not naming:
        return True
    stem = name
    if row.get("stem"):
        for suffix in row.get("required", []):
            if stem.endswith(f".{suffix}"):
                stem = stem[: -len(suffix) - 1]
                break
    return re.fullmatch(str(naming), stem) is not None


def check_path(
    rows: dict[str, dict[str, Any]] | None,
    kind: str,
    path: str,
    label: str,
) -> list[str]:
    """One manifest path against its kind's workspace, or no findings without a registry."""
    if not rows or not path:
        return []
    workspace = for_kind(rows, kind)
    if workspace is None:
        return [f"{label}: no workspace owns kind {kind!r}"]
    if workspace["root"] == "":
        if path not in workspace["files"]:
            return [f"{label}: {path} is not one of the package files"]
        return []
    if not path.startswith(workspace["root"]):
        return [f"{label}: {path} is not under {workspace['root']}"]
    name = path[len(workspace["root"]) :]
    if not _naming_matches(workspace, name):
        return [f"{label}: {path} does not match {workspace['id']} naming"]
    return []


def check_signoffs(manifest: dict[str, Any]) -> list[str]:
    """Every recorded contract has an independent pass, and no producer signs its own row."""
    findings: list[str] = []
    signoffs = manifest.get("signoff", [])
    if not isinstance(signoffs, list):
        return ["manifest: signoff must be a table array"]
    by_contract: dict[str, list[dict[str, Any]]] = {}
    for index, row in enumerate(signoffs):
        field = f"signoff[{index}]"
        if not isinstance(row, dict):
            findings.append(f"{field}: must be a table")
            continue
        for key in ("contract", "artefact", "producer", "checker", "verdict", "evidence"):
            if not row.get(key):
                findings.append(f"{field}: {key} is missing")
        if row.get("producer") and row.get("checker") and row["producer"] == row["checker"]:
            findings.append(f"{field}: the producer signs its own artefact")
        if row.get("verdict") not in (None, "pass", "fail"):
            findings.append(f"{field}: verdict must be pass or fail")
        contract = row.get("contract")
        if contract:
            by_contract.setdefault(str(contract), []).append(row)
    for section in ("drawing", "calculation"):
        for row in manifest.get(section, []):
            contract = row.get("contract")
            if not contract:
                continue
            rows = by_contract.get(str(contract), [])
            if not rows:
                findings.append(f"{row.get('id') or row.get('number') or section}: no sign-off")
            elif not any(item.get("verdict") == "pass" for item in rows):
                findings.append(
                    f"{row.get('id') or row.get('number') or section}: no passing sign-off"
                )
    return findings
