#!/usr/bin/env python3
"""Hold the vendored plant-data material to its provenance manifest.

`databank/plantdata/manifest.toml` records the upstream pins, licences,
original paths and checksums of the knowledge-graph, mass-balance and boiler
audit code adapted into `azoth.plant_data`, the new files beside them, and the
reference projects that were inspected but not vendored. This check is the
gate over the committed tree: every plant-data file has one row, every row
names a file with its recorded SHA-256, the counts are the pinned ones, and
NOTICE names the upstreams and licences.

    python tools/check_plantdata_manifest.py
"""

from __future__ import annotations

import hashlib
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "databank" / "plantdata" / "manifest.toml"
NOTICE = ROOT / "NOTICE"

PINS = {
    "pidkg": ("97e27f66ec3a4cfc62e5415b4b36d92ccb7d5b78", "MIT"),
    "mass-balance": ("29a028839d5ce588ba3a2fe249166fa16769bf98", "MIT"),
    "boiler-audit": ("0cac2dd61e70dacca4fd2052359e265ef4816f4d", "MIT"),
    "historiansim": ("14e616c382a9db8026cbb4ab86bdd803d56ca72e", "MIT"),
}

REFERENCES = {
    "HistorianRCA": "CC-BY-4.0",
    "Public-Chemical-Manufacturing-Datasets": "CC-BY-4.0",
    "industrial-ai-troubleshooting-agent": "Apache-2.0",
    "AI-PFD-Generator": "MIT",
}

EXPECTED = {"files": 50, "adapted": 39, "new": 10, "licence_files": 1}

NOTICE_NEEDLES = (
    "PID-to-Knowledge-Graph",
    PINS["pidkg"][0],
    "mass-balance-skill",
    PINS["mass-balance"][0],
    "Boiler-Energy-Efficiency-Audit",
    PINS["boiler-audit"][0],
    "HistorianSim",
    PINS["historiansim"][0],
    "HistorianRCA",
    "CC BY 4.0",
    "Public-Chemical-Manufacturing-Datasets",
    "industrial-ai-troubleshooting-agent",
    "Apache License, Version 2.0",
    "AI-PFD-Generator",
    "databank/plantdata/manifest.toml",
)


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_files() -> set[str]:
    files = {
        str(p.relative_to(ROOT))
        for p in (ROOT / "python" / "src" / "azoth" / "plant_data").rglob("*")
        if p.is_file() and "__pycache__" not in p.parts
    }
    files |= {
        str(p.relative_to(ROOT))
        for p in (ROOT / "skills" / "plant-data").rglob("SKILL.md")
        if p.is_file()
    }
    return files


def main() -> int:
    problems: list[str] = []
    if not MANIFEST.is_file():
        print(f"check_plantdata_manifest: {MANIFEST} is missing", file=sys.stderr)
        return 1
    manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    if manifest.get("schema_version") != 1:
        problems.append("schema_version must be 1")
    sources = {row["id"]: row for row in manifest.get("source", [])}
    for source_id, (commit, licence) in PINS.items():
        row = sources.get(source_id)
        if row is None:
            problems.append(f"source {source_id!r} is missing")
            continue
        if row.get("commit") != commit:
            problems.append(f"source {source_id!r}: commit is not {commit}")
        if row.get("licence") != licence:
            problems.append(f"source {source_id!r}: licence is not {licence}")
    references = {row["project"]: row for row in manifest.get("reference", [])}
    for project, licence in REFERENCES.items():
        row = references.get(project)
        if row is None:
            problems.append(f"reference {project!r} is missing")
            continue
        if row.get("licence") != licence:
            problems.append(f"reference {project!r}: licence is not {licence}")
        if not row.get("use"):
            problems.append(f"reference {project!r}: no use statement")
    counts = manifest.get("counts", {})
    if counts != EXPECTED:
        problems.append(f"counts are {counts}, expected {EXPECTED}")
    rows = manifest.get("file", [])
    if len(rows) != EXPECTED["files"]:
        problems.append(f"{len(rows)} file rows, expected {EXPECTED['files']}")
    seen: set[str] = set()
    for row in rows:
        rel = row.get("azoth", "")
        if rel in seen:
            problems.append(f"{rel}: duplicate row")
            continue
        seen.add(rel)
        path = ROOT / rel
        if not path.is_file():
            problems.append(f"{rel}: file is missing")
            continue
        if sha256(path) != row.get("sha256"):
            problems.append(f"{rel}: sha256 differs")
        kind = row.get("kind")
        if kind == "new":
            if row.get("licence") != "AGPL-3.0-or-later":
                problems.append(f"{rel}: new file licence must be AGPL-3.0-or-later")
            if row.get("source") or row.get("upstream"):
                problems.append(f"{rel}: new file must not name an upstream")
            continue
        source = row.get("source")
        if source not in sources:
            problems.append(f"{rel}: unknown source {source!r}")
        if row.get("licence") != "MIT":
            problems.append(f"{rel}: adapted file licence must be MIT")
        if not row.get("upstream"):
            problems.append(f"{rel}: adapted file has no upstream path")
        if len(str(row.get("upstream_sha256", ""))) != 64:
            problems.append(f"{rel}: upstream_sha256 is not a SHA-256")
        if kind not in ("adapted", "skill", "license"):
            problems.append(f"{rel}: unknown kind {kind!r}")
    missing = tree_files() - seen
    extra = seen - tree_files()
    if missing:
        problems.append(f"files in the tree with no manifest row: {sorted(missing)}")
    if extra:
        problems.append(f"manifest rows with no file in the tree: {sorted(extra)}")
    if not NOTICE.is_file():
        problems.append("NOTICE is missing")
    else:
        text = NOTICE.read_text(encoding="utf-8")
        for needle in NOTICE_NEEDLES:
            if needle not in text:
                problems.append(f"NOTICE does not name {needle!r}")
    if problems:
        print("check_plantdata_manifest:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(
        f"check_plantdata_manifest: OK ({counts['files']} files, "
        f"{counts['adapted']} adapted, {counts['new']} new, "
        f"{len(references)} references)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
