"""Re-hash a written packet and its referenced r-gen bundles.

Verification is read-only. It checks the bytes the manifest names, recomputes the scope
coverage and the signature bindings, parses every chat line, and re-inspects each referenced
r-gen bundle. It never upgrades a level the packet did not claim: a verified packet is not a
verified claim, a bundle's bytes are not a signed deploy, and an anchor in a chat line is not
a q-os event.
"""

from __future__ import annotations

import json
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final, cast

from . import canonical
from .documents import (
    SCHEMA_BRIEF,
    SCHEMA_CLAIMS,
    SCHEMA_COORDINATION,
    SCHEMA_LIMITS,
    SCHEMA_RGEN_REFS,
    SCHEMA_SCOPE,
    SCHEMA_SIGNATURES,
    SCHEMA_STUDY,
)
from .errors import RgenRefInvalid
from .rgen_ref import inspect_bundle

__all__ = ["DOCUMENT_ORDER", "VerifyReport", "verify_packet"]

DOCUMENT_ORDER: Final[tuple[str, ...]] = (
    "study",
    "brief",
    "scope",
    "claims",
    "rgen-refs",
    "limits",
    "coordination",
    "signatures",
)
_SCHEMAS: Final[dict[str, str]] = {
    "study": SCHEMA_STUDY,
    "brief": SCHEMA_BRIEF,
    "scope": SCHEMA_SCOPE,
    "claims": SCHEMA_CLAIMS,
    "rgen-refs": SCHEMA_RGEN_REFS,
    "limits": SCHEMA_LIMITS,
    "coordination": SCHEMA_COORDINATION,
    "signatures": SCHEMA_SIGNATURES,
}
_CONTROL_KEYS: Final[tuple[str, ...]] = (
    "packet",
    "rgen_bundle",
    "rgen_claim",
    "on_chain",
    "qos_lemma",
    "qos_anchor",
    "identity_verified",
)


@dataclass(frozen=True)
class VerifyReport:
    problems: tuple[str, ...]
    documents: int
    payloads: int
    rgen_bundles: int
    packet_hash: str
    levels: dict[str, str]

    @property
    def ok(self) -> bool:
        return not self.problems

    def to_dict(self) -> dict[str, Any]:
        return {
            "ok": self.ok,
            "documents": self.documents,
            "payloads": self.payloads,
            "rgen_bundles": self.rgen_bundles,
            "packet_hash": self.packet_hash,
            "levels": self.levels,
            "problems": list(self.problems),
        }


def _table(value: Any, path: str) -> Mapping[str, Any]:
    if not isinstance(value, dict):
        raise ValueError(f"{path}: expected an object, got {type(value).__name__}")
    return cast("Mapping[str, Any]", value)


def _inside(root: Path, relative: Any, path: str) -> Path:
    if not isinstance(relative, str):
        raise ValueError(f"{path}: expected a string")
    candidate = Path(relative)
    if candidate.is_absolute():
        raise ValueError(f"{path}: must be relative")
    resolved = (root / candidate).resolve()
    if resolved != root and root not in resolved.parents:
        raise ValueError(f"{path}: {relative!r} leaves the packet")
    return resolved


def _payload_lines(data: bytes, problems: list[str]) -> int:
    count = 0
    for number, line in enumerate(data.splitlines(), start=1):
        if not line.strip():
            continue
        try:
            value = json.loads(line)
        except json.JSONDecodeError as error:
            problems.append(f"chat line {number}: {error}")
            continue
        if not isinstance(value, dict) or value.get("kind") != "chat":
            problems.append(f"chat line {number}: expected a chat envelope")
            continue
        text = value.get("text")
        if not isinstance(text, str) or "qos-relay/1 " not in text:
            problems.append(f"chat line {number}: no qos-relay/1 marker")
            continue
        count += 1
    return count


def _chat_relay(data: bytes, packet_id: str, packet_hash: str, problems: list[str]) -> None:
    seen: set[str] = set()
    for number, line in enumerate(data.splitlines(), start=1):
        if not line.strip():
            continue
        try:
            value = json.loads(line)
        except json.JSONDecodeError:
            continue
        text = value.get("text") if isinstance(value, dict) else None
        if not isinstance(text, str) or " qos-relay/1 " not in text:
            continue
        raw = text.split(" qos-relay/1 ", 1)[1]
        try:
            relay = json.loads(raw)
        except json.JSONDecodeError as error:
            problems.append(f"chat line {number}: qos-relay/1 is not JSON ({error})")
            continue
        if not isinstance(relay, dict):
            problems.append(f"chat line {number}: qos-relay/1 is not an object")
            continue
        if relay.get("schema") != "qos-relay/1":
            problems.append(f"chat line {number}: wrong relay schema")
        if relay.get("packet") != packet_id:
            problems.append(f"chat line {number}: wrong packet id")
        if relay.get("packet_hash") != packet_hash:
            problems.append(f"chat line {number}: wrong packet hash")
        message_id = relay.get("msg")
        if not isinstance(message_id, str) or message_id in seen:
            problems.append(f"chat line {number}: missing or duplicate message id")
        else:
            seen.add(message_id)
        if "cap:" in text.lower():
            problems.append(f"chat line {number}: a capability token is present")


def _check_signatures(
    study: Mapping[str, Any],
    scope: Mapping[str, Any],
    signatures: Mapping[str, Any],
    hashes: Mapping[str, str],
    problems: list[str],
) -> None:
    signed = _table(signatures.get("signed_documents"), "signatures.signed_documents")
    expected = {name: hashes[name] for name in DOCUMENT_ORDER[:-1]}
    if dict(signed) != expected:
        problems.append("signatures.signed_documents does not name the preceding documents")
    scope_coverage = _table(scope.get("coverage"), "scope.coverage")
    if signatures.get("scope_coverage_hash") != canonical.hash_value(scope_coverage):
        problems.append("signatures.scope_coverage_hash does not name the coverage")
    status = signatures.get("status")
    if status != study.get("status"):
        problems.append("signatures.status does not match study.status")
    if status == "signed":
        for key, role in (("prepared_by", "originator"), ("checked_by", "checker")):
            block = signatures.get(key)
            if not isinstance(block, dict):
                problems.append(f"signatures.{key}: a signed packet needs this block")
                continue
            if block.get("role") != role:
                problems.append(f"signatures.{key}.role: expected {role!r}")
            if not block.get("name") or not block.get("at"):
                problems.append(f"signatures.{key}: name and at are required")
        obligations = scope.get("obligations")
        if isinstance(obligations, list):
            for row in obligations:
                if isinstance(row, dict) and row.get("verdict") not in ("PASS", "DISPENSED"):
                    problems.append(
                        f"scope {row.get('id')}: a signed packet needs PASS or DISPENSED"
                    )


def _check_rgen(
    bundle_document: Mapping[str, Any],
    packet: Path,
    rgen_paths: Mapping[str, str],
    problems: list[str],
) -> int:
    bundles = bundle_document.get("bundles")
    if not isinstance(bundles, list):
        problems.append("rgen-refs.bundles: expected an array")
        return 0
    for index, row in enumerate(bundles):
        if not isinstance(row, dict):
            problems.append(f"rgen-refs.bundles[{index}]: expected an object")
            continue
        identifier = row.get("id")
        if not isinstance(identifier, str):
            problems.append(f"rgen-refs.bundles[{index}]: expected an id")
            continue
        override = rgen_paths.get(identifier)
        stored = row.get("path")
        if override is not None:
            directory = Path(override)
            path_label = override
        elif isinstance(stored, str):
            try:
                directory = _inside(packet, stored, f"rgen-refs.{identifier}.path")
            except ValueError as error:
                problems.append(str(error))
                continue
            path_label = stored
        else:
            problems.append(f"rgen-refs.{identifier}: no bundle path and no --rgen override")
            continue
        try:
            bundle = inspect_bundle(
                directory,
                id=identifier,
                path=path_label,
                role=str(row.get("role")),
                note=str(row.get("note", "")),
                expected_calc_id=row.get("calc_id")
                if isinstance(row.get("calc_id"), str)
                else None,
            )
        except (RgenRefInvalid, ValueError) as error:
            problems.append(f"rgen-refs.{identifier}: {error}")
            continue
        actual = bundle.to_document()
        for key in (
            "manifest",
            "verdict",
            "quantity",
            "quality",
            "documents",
            "payloads",
            "anchors",
        ):
            if actual.get(key) != row.get(key):
                problems.append(f"rgen-refs.{identifier}.{key}: does not match the bundle")
    return len(bundles)


def verify_packet(
    directory: Path,
    rgen_paths: Mapping[str, str] | None = None,
) -> VerifyReport:
    """Verify a written packet; never writes."""
    problems: list[str] = []
    overrides = rgen_paths or {}
    root = directory.resolve()
    manifest_path = root / "manifest.json"
    if not manifest_path.is_file():
        return VerifyReport(
            problems=("manifest.json is absent",),
            documents=0,
            payloads=0,
            rgen_bundles=0,
            packet_hash="",
            levels={},
        )
    try:
        manifest = _table(canonical.load(manifest_path), "manifest")
    except (ValueError, OSError) as error:
        return VerifyReport(
            problems=(str(error),),
            documents=0,
            payloads=0,
            rgen_bundles=0,
            packet_hash="",
            levels={},
        )
    if manifest.get("schema") != "azoth.qos-packet/v1":
        problems.append("manifest.schema: expected azoth.qos-packet/v1")

    hashes: dict[str, str] = {}
    documents: dict[str, Mapping[str, Any]] = {}
    records = manifest.get("documents")
    if not isinstance(records, dict):
        problems.append("manifest.documents: expected an object")
        records = {}
    for name in DOCUMENT_ORDER:
        record = records.get(name)
        if not isinstance(record, dict):
            problems.append(f"manifest.documents.{name}: absent")
            continue
        try:
            path = _inside(root, record.get("path"), f"manifest.documents.{name}.path")
        except ValueError as error:
            problems.append(str(error))
            continue
        if not path.is_file():
            problems.append(f"manifest.documents.{name}: {path} is absent")
            continue
        actual = canonical.hash_bytes(path.read_bytes())
        if actual != record.get("hash"):
            problems.append(
                f"manifest.documents.{name}: hashes {actual}, recorded {record.get('hash')}"
            )
        hashes[name] = actual
        try:
            document = _table(canonical.load(path), f"documents/{name}.json")
        except (ValueError, OSError) as error:
            problems.append(str(error))
            continue
        if document.get("schema") != _SCHEMAS[name]:
            problems.append(f"documents/{name}.json: wrong schema")
        documents[name] = document

    if manifest.get("chain") != list(DOCUMENT_ORDER):
        problems.append("manifest.chain: does not name the eight documents in order")

    payload_records = manifest.get("payloads")
    if not isinstance(payload_records, dict):
        problems.append("manifest.payloads: expected an object")
        payload_records = {}
    payloads: dict[str, bytes] = {}
    for name in ("chat_jsonl", "chat_text"):
        record = payload_records.get(name)
        if not isinstance(record, dict):
            problems.append(f"manifest.payloads.{name}: absent")
            continue
        try:
            path = _inside(root, record.get("path"), f"manifest.payloads.{name}.path")
        except ValueError as error:
            problems.append(str(error))
            continue
        if not path.is_file():
            problems.append(f"manifest.payloads.{name}: {path} is absent")
            continue
        data = path.read_bytes()
        actual = canonical.hash_bytes(data)
        if actual != record.get("hash"):
            problems.append(
                f"manifest.payloads.{name}: hashes {actual}, recorded {record.get('hash')}"
            )
        payloads[name] = data

    packet_hash = ""
    if len(hashes) == len(DOCUMENT_ORDER):
        packet_hash = canonical.hash_value(
            {
                "schema": "azoth.qos-packet-digest/v1",
                "id": manifest.get("id"),
                "documents": hashes,
            }
        )
        if manifest.get("packet_hash") != packet_hash:
            problems.append("manifest.packet_hash: does not name the document graph")

    scope = documents.get("scope")
    if scope is not None:
        coverage = scope.get("coverage")
        if not isinstance(coverage, dict):
            problems.append("scope.coverage: expected an object")
        else:
            counted = {
                "total": 0,
                "with_evidence": 0,
                "pass": 0,
                "fail": 0,
                "blocked": 0,
                "dispensed": 0,
            }
            obligations = scope.get("obligations")
            if isinstance(obligations, list):
                for row in obligations:
                    if not isinstance(row, dict):
                        continue
                    counted["total"] += 1
                    if row.get("evidence"):
                        counted["with_evidence"] += 1
                    verdict = row.get("verdict")
                    if isinstance(verdict, str) and verdict.lower() in counted:
                        counted[verdict.lower()] += 1
            if dict(coverage) != counted:
                problems.append("scope.coverage: does not match the obligations")

    study = documents.get("study")
    signatures = documents.get("signatures")
    if study is not None and scope is not None and signatures is not None and hashes:
        try:
            _check_signatures(study, scope, signatures, hashes, problems)
        except ValueError as error:
            problems.append(f"signatures: {error}")

    rgen_document = documents.get("rgen-refs")
    rgen_count = 0
    if rgen_document is not None:
        rgen_count = _check_rgen(rgen_document, root, overrides, problems)

    counts = manifest.get("counts")
    if isinstance(counts, dict):
        expected_counts = {
            "obligations": len(scope.get("obligations", [])) if scope else 0,
            "claims": len(documents.get("claims", {}).get("claims", []))
            if documents.get("claims")
            else 0,
            "work_items": len(documents.get("coordination", {}).get("work_items", []))
            if documents.get("coordination")
            else 0,
            "signatures": (
                int(documents["signatures"].get("prepared_by") is not None)
                + int(documents["signatures"].get("checked_by") is not None)
                + len(documents["signatures"].get("signatures", []))
                if documents.get("signatures")
                else 0
            ),
            "rgen_bundles": rgen_count,
        }
        if dict(counts) != expected_counts:
            problems.append("manifest.counts: does not match the documents")

    chat = payloads.get("chat_jsonl")
    if chat is not None:
        _payload_lines(chat, problems)
        if isinstance(manifest.get("id"), str) and packet_hash:
            _chat_relay(chat, str(manifest["id"]), packet_hash, problems)

    levels: dict[str, str] = {}
    limits = documents.get("limits")
    if limits is not None:
        stored = limits.get("verification")
        if isinstance(stored, dict):
            for key in _CONTROL_KEYS:
                value = stored.get(key)
                if key == "identity_verified":
                    levels[key] = "true" if value is True else "false"
                elif isinstance(value, str):
                    levels[key] = value
                else:
                    levels[key] = "absent"
        else:
            problems.append("limits.verification: expected an object")
    levels["packet"] = "verified_by_azoth_qos" if not problems else "unverified"
    levels["rgen_bundle"] = (
        "verified_bytes"
        if rgen_count and not any("rgen-refs." in problem for problem in problems)
        else ("absent" if rgen_count == 0 else "unverified")
    )

    if manifest.get("packet_hash") != packet_hash and packet_hash:
        levels["packet"] = "unverified"

    return VerifyReport(
        problems=tuple(problems),
        documents=len(hashes),
        payloads=len(payloads),
        rgen_bundles=rgen_count,
        packet_hash=packet_hash,
        levels=levels,
    )
