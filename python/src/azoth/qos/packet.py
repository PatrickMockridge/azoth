"""Assemble a study into the q-os packet, and write the bytes its manifest names.

The packet is a producer, not a q-os client: it has no q-os dependency, opens no socket,
starts no process, writes no chain and knows no room capability. It runs no physics beyond
hashing evidence that already exists. The room-side operator posts the chat lines and
decides whether to publish a lemma or an anchor; this module does neither.
"""

from __future__ import annotations

import platform
import re
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final

from azoth import __version__ as azoth_version

from . import canonical
from .documents import (
    brief_document,
    claims_document,
    coordination_document,
    limits_document,
    rgen_document,
    scope_document,
    signatures_document,
    study_document,
)
from .errors import PacketRefused, RgenRefInvalid
from .render import render_chat
from .rgen_ref import RgenBundle, inspect_bundle
from .study import Study, load_study
from .verify import DOCUMENT_ORDER, VerifyReport, verify_packet

__all__ = ["SCHEMA_PACKET", "Packet", "build"]

SCHEMA_PACKET: Final[str] = "azoth.qos-packet/v1"
_DIGEST_SCHEMA: Final[str] = "azoth.qos-packet-digest/v1"
_QOS_COMMIT = re.compile(r"^(?:unspecified|[0-9a-fA-F]{7,40})$")


def _checkout(source: Path) -> str:
    for parent in (source, *source.parents):
        if (
            (parent / "pyproject.toml").is_file()
            and (parent / "validation").is_dir()
            and (parent / "python" / "src" / "azoth" / "__init__.py").is_file()
        ):
            return "checkout"
    return "wheel"


def environment(qos_commit: str) -> dict[str, Any]:
    """The identity that is deliberately outside the hashed document graph."""
    if not _QOS_COMMIT.match(qos_commit):
        raise PacketRefused(
            "qos_commit must be 'unspecified' or a 7..40 character hexadecimal commit"
        )
    return {
        "azoth_version": azoth_version,
        "python": platform.python_version(),
        "platform": platform.platform(),
        "source": _checkout(Path(__file__).resolve()),
        "qos_contact": "none",
        "qos_commit": qos_commit,
    }


def _bundle(
    ref_id: str,
    role: str,
    note: str,
    calc_id: str | None,
    directory: Path,
    label: str,
) -> RgenBundle:
    try:
        return inspect_bundle(
            directory,
            id=ref_id,
            path=label,
            role=role,
            note=note,
            expected_calc_id=calc_id,
        )
    except RgenRefInvalid as error:
        raise RgenRefInvalid(f"{ref_id}: {error}") from error


def _bundles(
    study: Study, rgen_paths: Mapping[str, str] | None
) -> tuple[tuple[RgenBundle, ...], dict[str, str]]:
    overrides = dict(rgen_paths or {})
    known = {ref.id for ref in study.rgen_refs}
    unknown = set(overrides) - known
    if unknown:
        raise PacketRefused(f"--rgen names {sorted(unknown)}, which the study does not declare")
    bundles: list[RgenBundle] = []
    resolved: dict[str, str] = {}
    for ref in study.rgen_refs:
        override = overrides.get(ref.id)
        if override is not None:
            directory = Path(override).resolve()
            label = override
        else:
            directory = (study.directory / ref.path).resolve()
            label = ref.path
        if not directory.is_dir():
            raise PacketRefused(f"rgen {ref.id!r}: {label!r} is not a directory")
        bundles.append(_bundle(ref.id, ref.role, ref.note, ref.calc_id, directory, label))
        resolved[ref.id] = str(directory)
    return tuple(bundles), resolved


def _counts(documents: Mapping[str, Mapping[str, Any]], rgen_count: int) -> dict[str, int]:
    scope = documents["scope"].get("obligations", [])
    claims = documents["claims"].get("claims", [])
    work_items = documents["coordination"].get("work_items", [])
    signatures = documents["signatures"]
    return {
        "obligations": len(scope) if isinstance(scope, list) else 0,
        "claims": len(claims) if isinstance(claims, list) else 0,
        "work_items": len(work_items) if isinstance(work_items, list) else 0,
        "signatures": int(signatures.get("prepared_by") is not None)
        + int(signatures.get("checked_by") is not None)
        + len(signatures.get("signatures", [])),
        "rgen_bundles": rgen_count,
    }


@dataclass(frozen=True)
class Packet:
    """The documents, their hashes, the payloads, the manifest and the bundle paths."""

    study: Study
    documents: dict[str, dict[str, Any]]
    hashes: dict[str, str]
    manifest: dict[str, Any]
    chat_jsonl: bytes
    chat_text: bytes
    inputs: bytes
    bundle_paths: dict[str, str]

    def write(self, directory: Path, *, force: bool = False) -> None:
        """Write exactly the canonical bytes each hash names, then verify the result."""
        if directory.exists() and any(directory.iterdir()) and not force:
            raise PacketRefused(f"{directory} is not empty; pass --force to write into it")
        documents_dir = directory / "documents"
        payloads_dir = directory / "payloads"
        documents_dir.mkdir(parents=True, exist_ok=True)
        payloads_dir.mkdir(parents=True, exist_ok=True)

        for name in DOCUMENT_ORDER:
            data = canonical.dumps(self.documents[name])
            if canonical.hash_bytes(data) != self.hashes[name]:
                raise PacketRefused(f"documents/{name}.json hashes differently from its record")
            (documents_dir / f"{name}.json").write_bytes(data)
        (payloads_dir / "chat.jsonl").write_bytes(self.chat_jsonl)
        (payloads_dir / "chat.txt").write_bytes(self.chat_text)
        (directory / "manifest.json").write_bytes(canonical.dumps(self.manifest))
        (directory / "inputs.json").write_bytes(self.inputs)

        report = verify_packet(directory, self.bundle_paths)
        if not report.ok:
            raise PacketRefused("the written packet does not verify: " + "; ".join(report.problems))


def build(
    study_path: Path,
    *,
    rgen_paths: Mapping[str, str] | None = None,
    qos_commit: str = "unspecified",
) -> Packet:
    """Build the packet in memory; :meth:`Packet.write` writes and verifies it."""
    study = load_study(study_path)
    bundles, bundle_paths = _bundles(study, rgen_paths)

    study_doc = study_document(study)
    study_hash = canonical.hash_value(study_doc)
    brief = brief_document(study, study_hash)
    brief_hash = canonical.hash_value(brief)
    scope = scope_document(study, brief_hash)
    scope_hash = canonical.hash_value(scope)
    claims = claims_document(study, scope_hash)
    claims_hash = canonical.hash_value(claims)
    rgen = rgen_document(bundles, claims_hash)
    rgen_hash = canonical.hash_value(rgen)
    limits = limits_document(study, bundles, rgen_hash)
    limits_hash = canonical.hash_value(limits)
    coordination = coordination_document(study, limits_hash)
    coordination_hash = canonical.hash_value(coordination)

    documents: dict[str, dict[str, Any]] = {
        "study": study_doc,
        "brief": brief,
        "scope": scope,
        "claims": claims,
        "rgen-refs": rgen,
        "limits": limits,
        "coordination": coordination,
    }
    hashes = {name: canonical.hash_value(document) for name, document in documents.items()}
    signatures = signatures_document(study, coordination_hash, hashes)
    documents["signatures"] = signatures
    hashes["signatures"] = canonical.hash_value(signatures)

    packet_hash = canonical.hash_value(
        {
            "schema": _DIGEST_SCHEMA,
            "id": study.id,
            "documents": {name: hashes[name] for name in DOCUMENT_ORDER},
        }
    )
    chat_jsonl, chat_text = render_chat(study, packet_hash)

    manifest: dict[str, Any] = {
        "schema": SCHEMA_PACKET,
        "id": study.id,
        "title": study.title,
        "project": study.project,
        "status": study.status,
        "packet_hash": packet_hash,
        "documents": {
            name: {
                "path": f"documents/{name}.json",
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": hashes[name],
            }
            for name in DOCUMENT_ORDER
        },
        "payloads": {
            "chat_jsonl": {
                "path": "payloads/chat.jsonl",
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": canonical.hash_bytes(chat_jsonl),
            },
            "chat_text": {
                "path": "payloads/chat.txt",
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": canonical.hash_bytes(chat_text),
            },
        },
        "chain": list(DOCUMENT_ORDER),
        "counts": _counts(documents, len(bundles)),
        "rgen": {"count": len(bundles), "refs_hash": hashes["rgen-refs"]}
        if bundles
        else {"count": 0},
        "environment": environment(qos_commit),
        "limits": {
            "status": limits["status"],
            "statement": limits["statement"],
            "verification": dict(limits["verification"]),
        },
    }

    return Packet(
        study=study,
        documents=documents,
        hashes=hashes,
        manifest=manifest,
        chat_jsonl=chat_jsonl,
        chat_text=chat_text,
        inputs=canonical.dumps(study_doc),
        bundle_paths=bundle_paths,
    )


def verify(directory: Path, rgen_paths: Mapping[str, str] | None = None) -> VerifyReport:
    """Re-export the verifier beside the builder."""
    return verify_packet(directory, rgen_paths)


__all__ += ["verify"]
