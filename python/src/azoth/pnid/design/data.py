"""Locating the packaged P&ID design data."""

from __future__ import annotations

import tomllib
from pathlib import Path

from azoth._data import find


def path(relative: str) -> Path:
    """A file under ``databank/pidgen`` as shipped in the checkout or wheel."""
    return find(f"databank/pidgen/{relative}")


def practice_index() -> dict:
    return tomllib.loads(path("practices/index.toml").read_text(encoding="utf-8"))
