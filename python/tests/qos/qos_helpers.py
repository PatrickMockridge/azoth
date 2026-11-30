"""Helpers shared by the q-os packet tests.

A module rather than a ``conftest.py`` because the test tree has a root conftest and mypy
refuses two files with the same module name.
"""

from __future__ import annotations

import shutil
from pathlib import Path
from typing import Any

from azoth.qos import canonical
from azoth.qos.rgen_ref import EXPECTED_ANCHORS

FIXTURES = Path(__file__).resolve().parent / "fixtures"


def study_dir() -> Path:
    return FIXTURES / "pump"


def study_path() -> Path:
    return study_dir() / "study.toml"


def study_copy(tmp_path: Path) -> Path:
    """A writable copy of the pump fixture; return its study.toml."""
    target = tmp_path / "study"
    shutil.copytree(study_dir(), target)
    return target / "study.toml"


def rgen_bundle(tmp_path: Path) -> Path:
    return make_rgen_bundle(tmp_path / "rgen")


def make_rgen_bundle(
    root: Path,
    *,
    calc_id: str = "eos.antoine_vapor_pressure",
    quantity: int = 5,
    verdict: str = "valid",
) -> Path:
    """A synthetic bundle with the seven documents and payloads r-gen names."""
    root.mkdir(parents=True, exist_ok=True)
    (root / "documents").mkdir(exist_ok=True)
    (root / "payloads").mkdir(exist_ok=True)
    documents: dict[str, dict[str, Any]] = {
        name: {"schema": f"azoth.{name}/v1", "calc_id": calc_id} for _, name, _ in EXPECTED_ANCHORS
    }
    hashes = {name: canonical.hash_value(document) for name, document in documents.items()}
    for name, document in documents.items():
        (root / "documents" / f"{name}.json").write_bytes(canonical.dumps(document))
    anchors = [
        {
            "kind": kind,
            "hash": hashes[name],
            "parentHash": "" if parent == "" else hashes[parent],
        }
        for kind, name, parent in EXPECTED_ANCHORS
    ]
    payloads: dict[str, Any] = {
        "claim": {"calc_id": calc_id, "quantity": quantity},
        "validation": {"verdict": verdict},
        "anchors": anchors,
    }
    payload_hashes = {name: canonical.hash_value(value) for name, value in payloads.items()}
    for name, value in payloads.items():
        (root / "payloads" / f"{name}.json").write_bytes(canonical.dumps(value))
    manifest = {
        "schema": "azoth.rgen-bundle/v1",
        "calc_id": calc_id,
        "documents": {
            name: {
                "path": f"documents/{name}.json",
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": hashes[name],
            }
            for name in documents
        },
        "payloads": payload_hashes,
        "quantity": {"unit": "validated-cases", "value": quantity},
        "quality": {
            "completeness": 5,
            "correctness": 5,
            "traceability": 5,
            "fitness": 5,
        },
        "verdict": verdict,
    }
    (root / "manifest.json").write_bytes(canonical.dumps(manifest))
    return root
