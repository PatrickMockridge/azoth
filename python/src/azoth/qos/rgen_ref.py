"""Read an r-gen bundle as a reference, and hold it to its own hashes.

The q-os packet does not embed an r-gen bundle and does not import r-gen. It reads the
bundle's manifest, re-hashes every document and payload, checks the seven anchors are
parent-before-child, and records metadata and hashes only. The r-gen harness remains the
thing that checks the claim semantics and signs the deploy; this module only says the bytes
are the bytes the bundle names.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final, cast

from . import canonical
from .errors import RgenRefInvalid

__all__ = ["EXPECTED_ANCHORS", "RgenBundle", "inspect_bundle"]

_SCHEMA_BUNDLE: Final[str] = "azoth.rgen-bundle/v1"
_QUALITY_KEYS: Final[tuple[str, ...]] = (
    "completeness",
    "correctness",
    "traceability",
    "fitness",
)
_VERDICTS: Final[tuple[str, ...]] = ("valid", "partial", "invalid")
_RGEN_ROLES: Final[tuple[str, ...]] = ("claim", "cross-check", "demonstration")

#: The anchors the r-gen contract expects, parent before child.
EXPECTED_ANCHORS: Final[tuple[tuple[str, str, str], ...]] = (
    ("azoth:definition", "definition", ""),
    ("azoth:build", "build", "definition"),
    ("azoth:statement", "statement", "build"),
    ("azoth:cases", "cases", "statement"),
    ("azoth:agreement", "agreement", "cases"),
    ("azoth:quality", "quality", "agreement"),
    ("azoth:validation", "validation-evidence", "quality"),
)


@dataclass(frozen=True)
class RgenBundle:
    """The metadata a packet may reference, and the paths it was read from."""

    id: str
    path: str
    role: str
    note: str
    calc_id: str
    manifest_hash: str
    verdict: str
    quantity: dict[str, Any]
    quality: dict[str, int]
    documents: dict[str, str]
    payloads: dict[str, str]
    anchors: list[dict[str, str]]

    def to_document(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "path": self.path,
            "role": self.role,
            "note": self.note,
            "calc_id": self.calc_id,
            "schema": _SCHEMA_BUNDLE,
            "manifest": {
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": self.manifest_hash,
            },
            "verdict": self.verdict,
            "quantity": self.quantity,
            "quality": self.quality,
            "documents": self.documents,
            "payloads": self.payloads,
            "anchors": self.anchors,
        }


def _table(value: Any, path: str) -> Mapping[str, Any]:
    if not isinstance(value, dict):
        raise RgenRefInvalid(f"{path}: expected an object, got {type(value).__name__}")
    return cast("Mapping[str, Any]", value)


def _inside(root: Path, relative: str, path: str) -> Path:
    candidate = Path(relative)
    if candidate.is_absolute():
        raise RgenRefInvalid(f"{path}: bundle paths must be relative")
    root = root.resolve()
    resolved = (root / candidate).resolve()
    if resolved != root and root not in resolved.parents:
        raise RgenRefInvalid(f"{path}: {relative!r} leaves the bundle")
    if not resolved.is_file():
        raise RgenRefInvalid(f"{path}: {relative!r} is absent")
    return resolved


def _quality(value: Any, path: str) -> dict[str, int]:
    table = _table(value, path)
    if set(table) != set(_QUALITY_KEYS):
        raise RgenRefInvalid(f"{path}: quality must be exactly {list(_QUALITY_KEYS)}")
    out: dict[str, int] = {}
    for key in _QUALITY_KEYS:
        score = table[key]
        if isinstance(score, bool) or not isinstance(score, int) or not 1 <= score <= 5:
            raise RgenRefInvalid(f"{path}.{key}: expected an integer 1..5")
        out[key] = score
    return out


def _quantity(value: Any, path: str) -> dict[str, Any]:
    table = _table(value, path)
    if table.get("unit") != "validated-cases":
        raise RgenRefInvalid(f"{path}.unit: expected 'validated-cases'")
    count = table.get("value")
    if isinstance(count, bool) or not isinstance(count, int) or count < 1:
        raise RgenRefInvalid(f"{path}.value: expected an integer of at least 1")
    return {"unit": "validated-cases", "value": count}


def inspect_bundle(
    directory: Path,
    *,
    id: str,
    path: str,
    role: str,
    note: str,
    expected_calc_id: str | None,
) -> RgenBundle:
    """Read a bundle and refuse it unless every recorded hash holds."""
    if role not in _RGEN_ROLES:
        raise RgenRefInvalid(f"{id}: role {role!r} is not one of {_RGEN_ROLES}")
    manifest_path = _inside(directory, "manifest.json", f"{id}.manifest")
    manifest_bytes = manifest_path.read_bytes()
    manifest = _table(canonical.load(manifest_path), f"{id}.manifest")
    if manifest.get("schema") != _SCHEMA_BUNDLE:
        raise RgenRefInvalid(f"{id}: schema must be {_SCHEMA_BUNDLE!r}")
    calc_id = manifest.get("calc_id")
    if not isinstance(calc_id, str) or calc_id == "":
        raise RgenRefInvalid(f"{id}.calc_id: expected a non-empty string")
    if expected_calc_id is not None and calc_id != expected_calc_id:
        raise RgenRefInvalid(
            f"{id}: the bundle is for {calc_id!r}, not the declared {expected_calc_id!r}"
        )
    verdict = manifest.get("verdict")
    if verdict not in _VERDICTS:
        raise RgenRefInvalid(f"{id}.verdict: {verdict!r} is not one of {_VERDICTS}")
    quantity = _quantity(manifest.get("quantity"), f"{id}.quantity")
    quality = _quality(manifest.get("quality"), f"{id}.quality")

    documents_table = _table(manifest.get("documents"), f"{id}.documents")
    expected_names = tuple(name for _, name, _ in EXPECTED_ANCHORS)
    if set(documents_table) != set(expected_names):
        raise RgenRefInvalid(
            f"{id}.documents: expected {list(expected_names)}, got {sorted(documents_table)}"
        )
    documents: dict[str, str] = {}
    for name in expected_names:
        record = _table(documents_table[name], f"{id}.documents.{name}")
        relative = record.get("path")
        if not isinstance(relative, str):
            raise RgenRefInvalid(f"{id}.documents.{name}.path: expected a string")
        path_on_disk = _inside(directory, relative, f"{id}.documents.{name}.path")
        actual = canonical.hash_bytes(path_on_disk.read_bytes())
        recorded = record.get("hash")
        if actual != recorded:
            raise RgenRefInvalid(f"{id}.documents.{name}: hashes {actual}, recorded {recorded}")
        if record.get("algorithm") != canonical.HASH_ALGORITHM:
            raise RgenRefInvalid(
                f"{id}.documents.{name}.algorithm: expected {canonical.HASH_ALGORITHM!r}"
            )
        documents[name] = actual

    payloads_table = _table(manifest.get("payloads"), f"{id}.payloads")
    expected_payloads = ("claim", "validation", "anchors")
    if set(payloads_table) != set(expected_payloads):
        raise RgenRefInvalid(
            f"{id}.payloads: expected {list(expected_payloads)}, got {sorted(payloads_table)}"
        )
    payloads: dict[str, str] = {}
    for name in expected_payloads:
        path_on_disk = _inside(directory, f"payloads/{name}.json", f"{id}.payloads.{name}")
        actual = canonical.hash_value(canonical.load(path_on_disk))
        recorded = payloads_table[name]
        if actual != recorded:
            raise RgenRefInvalid(f"{id}.payloads.{name}: hashes {actual}, recorded {recorded}")
        payloads[name] = actual

    anchors_path = _inside(directory, "payloads/anchors.json", f"{id}.anchors")
    anchors_value = canonical.load(anchors_path)
    if not isinstance(anchors_value, list) or len(anchors_value) != len(EXPECTED_ANCHORS):
        raise RgenRefInvalid(f"{id}.anchors: expected {len(EXPECTED_ANCHORS)} anchors")
    anchors: list[dict[str, str]] = []
    seen: set[str] = set()
    for index, (kind, name, parent_name) in enumerate(EXPECTED_ANCHORS):
        anchor = _table(anchors_value[index], f"{id}.anchors[{index}]")
        if anchor.get("kind") != kind:
            raise RgenRefInvalid(f"{id}.anchors[{index}].kind: expected {kind!r}")
        digest = anchor.get("hash")
        if digest != documents[name]:
            raise RgenRefInvalid(f"{id}.anchors[{index}]: does not name {name}'s hash")
        parent_hash = anchor.get("parentHash")
        expected_parent = "" if parent_name == "" else documents[parent_name]
        if parent_hash != expected_parent:
            raise RgenRefInvalid(
                f"{id}.anchors[{index}].parentHash: expected "
                f"{expected_parent!r}, got {parent_hash!r}"
            )
        if parent_hash not in ("",) and parent_hash not in seen:
            raise RgenRefInvalid(f"{id}.anchors[{index}]: parent is not yet anchored")
        seen.add(str(digest))
        anchors.append({"kind": kind, "hash": str(digest), "parentHash": str(parent_hash)})

    return RgenBundle(
        id=id,
        path=path,
        role=role,
        note=note,
        calc_id=calc_id,
        manifest_hash=canonical.hash_bytes(manifest_bytes),
        verdict=str(verdict),
        quantity=quantity,
        quality=quality,
        documents=documents,
        payloads=payloads,
        anchors=anchors,
    )
