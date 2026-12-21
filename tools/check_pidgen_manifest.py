#!/usr/bin/env python3
"""Hold the vendored P&ID design material to its provenance manifest.

`databank/pidgen/manifest.toml` records the upstream pin, licence, original
path and checksum of every file copied or adapted from ScottDuncanAI's
AI-PID-Generator. This check is the gate over the committed tree: every
vendored file has one row, every row names a file with its recorded SHA-256,
the counts are the pinned ones, and NOTICE names the upstream and licences.

    python tools/check_pidgen_manifest.py
"""

from __future__ import annotations

import hashlib
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "databank" / "pidgen" / "manifest.toml"
NOTICE = ROOT / "NOTICE"
PIN = "758c26caaf34462b3e79640b3771fe61bd506e89"

EXPECTED = {
    "files": 178,
    "symbols": 131,
    "practices": 16,
    "engine_files": 13,
}


def sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_files() -> set[str]:
    files: set[str] = set()
    symbols = ROOT / "databank" / "pidgen" / "symbols"
    files |= {str(p.relative_to(ROOT)) for p in symbols.rglob("*") if p.is_file()}
    practices = ROOT / "databank" / "pidgen" / "practices"
    files |= {str(p.relative_to(ROOT)) for p in practices.glob("*.md") if p.name != "index.toml"}
    dexpi = ROOT / "databank" / "pidgen" / "dexpi"
    files |= {str(p.relative_to(ROOT)) for p in dexpi.rglob("*") if p.is_file()}
    examples = ROOT / "databank" / "pidgen" / "examples"
    files |= {str(p.relative_to(ROOT)) for p in examples.rglob("*") if p.is_file()}
    for name in (
        "templates.md",
        "review-checklist.md",
        "isa-conventions.md",
        "layout-rules.md",
        "symbol-index.md",
        "profiles/isa-ansi-d.toml",
        "LICENSE-MIT",
    ):
        files.add(f"databank/pidgen/{name}")
    design = ROOT / "python" / "src" / "azoth" / "pnid" / "design"
    files |= {
        str((design / name).relative_to(ROOT))
        for name in (
            "check_model.py",
            "elaborate.py",
            "families.py",
            "isa.py",
            "model.py",
            "profile.py",
            "symbol_map.py",
            "templates.py",
            "__main__.py",
            "cli.py",
        )
    }
    files |= {str(p.relative_to(ROOT)) for p in (design / "rules").glob("*.py")}
    return files


def main() -> int:
    problems: list[str] = []
    if not MANIFEST.is_file():
        print(f"check_pidgen_manifest: {MANIFEST} is missing", file=sys.stderr)
        return 1
    manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    if manifest.get("schema_version") != 1:
        problems.append("schema_version is not 1")
    upstream = manifest.get("upstream") or {}
    if upstream.get("commit") != PIN:
        problems.append(f"upstream.commit is not the pin {PIN}")
    if upstream.get("licence") != "MIT":
        problems.append("upstream.licence is not MIT")
    counts = manifest.get("counts") or {}
    for key, expected in EXPECTED.items():
        if counts.get(key) != expected:
            problems.append(f"counts.{key} is {counts.get(key)}, expected {expected}")

    rows = manifest.get("file") or []
    if len(rows) != EXPECTED["files"]:
        problems.append(f"manifest has {len(rows)} rows, expected {EXPECTED['files']}")
    paths = [row.get("azoth") for row in rows]
    if len(set(paths)) != len(paths):
        problems.append("manifest repeats an azoth path")
    listed = {str(path) for path in paths if path}
    expected = tree_files()
    if listed != expected:
        missing = sorted(expected - listed)
        extra = sorted(listed - expected)
        problems.append(f"manifest/tree differ: missing {missing[:6]}, extra {extra[:6]}")

    for row in rows:
        path = row.get("azoth") or ""
        resolved = ROOT / path
        if not resolved.is_file():
            problems.append(f"{path}: missing")
            continue
        if row.get("sha256") != sha256(resolved):
            problems.append(f"{path}: sha256 differs")
        if not row.get("upstream"):
            problems.append(f"{path}: no upstream path")
        if row.get("licence") not in ("MIT", "CC0-1.0", "CC-BY-4.0"):
            problems.append(f"{path}: unexpected licence {row.get('licence')!r}")
        if row.get("kind") == "symbol" and row.get("licence") != "CC0-1.0":
            problems.append(f"{path}: symbol is not CC0-1.0")
        if row.get("kind") == "dexpi-schema" and row.get("licence") != "CC-BY-4.0":
            problems.append(f"{path}: DEXPI schema is not CC-BY-4.0")

    if not NOTICE.is_file():
        problems.append("NOTICE is missing")
    else:
        notice = NOTICE.read_text(encoding="utf-8")
        for needle in ("Scott Duncan", "AI-PID-Generator", PIN, "CC0 1.0", "CC BY 4.0"):
            if needle not in notice:
                problems.append(f"NOTICE does not name {needle!r}")

    if problems:
        print("check_pidgen_manifest:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(
        f"check_pidgen_manifest: OK ({len(rows)} files, {EXPECTED['symbols']} symbols, "
        f"{EXPECTED['practices']} practice pages)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
