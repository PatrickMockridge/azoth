"""The P&ID palette-to-symbol table covers the palette and its Rust table is current."""

from __future__ import annotations

import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def test_the_mapping_table_is_current() -> None:
    result = subprocess.run(
        [sys.executable, "tools/gen_pnid_mapping.py", "--check"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 0, result.stdout + result.stderr


def test_every_palette_id_has_one_row() -> None:
    table = tomllib.loads((ROOT / "specs" / "pnid" / "unit_ops.toml").read_text(encoding="utf-8"))
    ids = sorted(
        tomllib.loads(path.read_text(encoding="utf-8"))["id"]
        for path in (ROOT / "specs" / "unit_ops").rglob("*.toml")
    )
    rows = [row["azoth_id"] for row in table["unit"]]
    assert sorted(rows) == ids
    assert len(rows) == len(set(rows))
    for row in table["unit"]:
        assert row["symbol"]
        assert row["disposition"] in {"faithful", "lossy", "refused"}
