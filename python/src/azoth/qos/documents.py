"""Build the eight documents of a q-os packet.

The order is the order of the evidence: what the study is, the brief it answers, the numbered
scope, the claims and their evidence, the r-gen references, the limits of what is verified,
the coordination record, and the signatures over the documents before them. Each document
names its parent by name and hash; the manifest repeats the order.
"""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any, Final

from . import canonical
from .rgen_ref import RgenBundle
from .study import Claim, Evidence, Obligation, Signature, Study

__all__ = [
    "SCHEMA_BRIEF",
    "SCHEMA_CLAIMS",
    "SCHEMA_COORDINATION",
    "SCHEMA_LIMITS",
    "SCHEMA_RGEN_REFS",
    "SCHEMA_SCOPE",
    "SCHEMA_SIGNATURES",
    "SCHEMA_STUDY",
    "brief_document",
    "claims_document",
    "coordination_document",
    "coverage",
    "limits_document",
    "rgen_document",
    "scope_document",
    "signatures_document",
    "study_document",
]

SCHEMA_STUDY: Final[str] = "azoth.qos-study/v1"
SCHEMA_BRIEF: Final[str] = "azoth.qos-brief/v1"
SCHEMA_SCOPE: Final[str] = "azoth.qos-scope/v1"
SCHEMA_CLAIMS: Final[str] = "azoth.qos-claims/v1"
SCHEMA_RGEN_REFS: Final[str] = "azoth.qos-rgen-refs/v1"
SCHEMA_LIMITS: Final[str] = "azoth.qos-limits/v1"
SCHEMA_COORDINATION: Final[str] = "azoth.qos-coordination/v1"
SCHEMA_SIGNATURES: Final[str] = "azoth.qos-signatures/v1"

_DOMAIN: Final[dict[str, Any]] = {
    "name": "process",
    "card_required": True,
    "eos_required": True,
}


def _parent(name: str, digest: str) -> dict[str, str]:
    return {"name": name, "hash": digest}


def _coverage(obligations: Sequence[Obligation]) -> dict[str, int]:
    counts = {
        "total": len(obligations),
        "with_evidence": 0,
        "pass": 0,
        "fail": 0,
        "blocked": 0,
        "dispensed": 0,
    }
    for obligation in obligations:
        if obligation.evidence:
            counts["with_evidence"] += 1
        key = obligation.verdict.lower()
        if key in counts:
            counts[key] += 1
    return counts


def coverage(study: Study) -> dict[str, int]:
    """The scope coverage the packet states and the verifier recomputes."""
    return _coverage(study.obligations)


def study_document(study: Study) -> dict[str, Any]:
    roles: list[dict[str, Any]] = []
    for role in study.roles:
        row: dict[str, Any] = {"id": role.id, "name": role.name, "role": role.role}
        if role.organisation is not None:
            row["organisation"] = role.organisation
        roles.append(row)
    rgen = [
        {
            "id": ref.id,
            "path": ref.path,
            "role": ref.role,
            "note": ref.note,
            "calc_id": ref.calc_id,
        }
        for ref in study.rgen_refs
    ]
    return {
        "schema": SCHEMA_STUDY,
        "parent": None,
        "id": study.id,
        "title": study.title,
        "project": study.project,
        "room_label": study.room_label,
        "status": study.status,
        "roles": roles,
        "deliverables": [
            {
                "name": item.name,
                "path": item.path,
                "algorithm": canonical.HASH_ALGORITHM,
                "hash": item.hash,
                "size": item.size,
            }
            for item in study.deliverables
        ],
        "rgen": rgen,
        "limits": {
            "status": study.limits.status,
            "statement": study.limits.statement,
            "non_goals": list(study.limits.non_goals),
            "unresolved": list(study.limits.unresolved),
        },
        "domain": dict(_DOMAIN),
    }


def brief_document(study: Study, study_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_BRIEF,
        "parent": _parent("study", study_hash),
        "title": study.brief_title,
        "source": study.brief_path.relative_to(study.directory).as_posix(),
        "text": study.brief_text,
        "text_hash": canonical.hash_bytes(study.brief_text.encode("utf-8")),
    }


def _obligation_row(study: Study, obligation: Obligation) -> dict[str, Any]:
    originator = obligation.originator or (
        study.prepared_by.name if study.prepared_by is not None else ""
    )
    checker = obligation.checker or (study.checked_by.name if study.checked_by is not None else "")
    return {
        "id": obligation.id,
        "text": obligation.text,
        "check": obligation.check,
        "verdict": obligation.verdict,
        "evidence": list(obligation.evidence),
        "originator": originator,
        "checker": checker,
    }


def scope_document(study: Study, brief_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_SCOPE,
        "parent": _parent("brief", brief_hash),
        "obligations": [_obligation_row(study, obligation) for obligation in study.obligations],
        "coverage": coverage(study),
    }


def _evidence_row(evidence: Evidence) -> dict[str, Any]:
    row: dict[str, Any] = {"kind": evidence.kind}
    if evidence.path is not None:
        row["path"] = evidence.path
        row["algorithm"] = canonical.HASH_ALGORITHM
        row["hash"] = evidence.hash
        row["size"] = evidence.size
    if evidence.rgen_ref is not None:
        row["rgen_ref"] = evidence.rgen_ref
    if evidence.calc_id is not None:
        row["calc_id"] = evidence.calc_id
    return row


def _claim_row(claim: Claim) -> dict[str, Any]:
    row: dict[str, Any] = {
        "id": claim.id,
        "kind": claim.kind,
        "statement": claim.statement,
        "obligations": list(claim.obligations),
        "verdict": claim.verdict,
        "evidence": [_evidence_row(evidence) for evidence in claim.evidence],
    }
    if claim.kind == "calculation":
        row["card"] = claim.card
        row["eos"] = claim.eos
        row["state"] = claim.state
    return row


def claims_document(study: Study, scope_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_CLAIMS,
        "parent": _parent("scope", scope_hash),
        "claims": [_claim_row(claim) for claim in study.claims],
    }


def rgen_document(bundles: Sequence[RgenBundle], claims_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_RGEN_REFS,
        "parent": _parent("claims", claims_hash),
        "count": len(bundles),
        "bundles": [bundle.to_document() for bundle in bundles],
    }


def _verification_levels(bundles: Sequence[RgenBundle]) -> dict[str, Any]:
    return {
        "packet": "verified_by_azoth_qos",
        "rgen_bundle": "verified_bytes" if bundles else "absent",
        "rgen_claim": "not_checked",
        "on_chain": "not_checked",
        "qos_lemma": "not_published",
        "qos_anchor": "not_published",
        "identity_verified": False,
    }


def limits_document(study: Study, bundles: Sequence[RgenBundle], rgen_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_LIMITS,
        "parent": _parent("rgen-refs", rgen_hash),
        "status": study.limits.status,
        "statement": study.limits.statement,
        "non_goals": list(study.limits.non_goals),
        "unresolved": list(study.limits.unresolved),
        "verification": _verification_levels(bundles),
        "note": (
            "A verified packet is not a verified claim. The packet re-hashes its own bytes "
            "and the referenced r-gen bundles; it does not check the claim's semantics, "
            "deploy a bundle, read a chain, publish a q-os lemma or anchor, or verify an "
            "identity."
        ),
    }


def coordination_document(study: Study, limits_hash: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA_COORDINATION,
        "parent": _parent("limits", limits_hash),
        "work_items": [
            {
                "id": item.id,
                "title": item.title,
                "owner": item.owner,
                "checker": item.checker,
                "state": item.state,
                "acceptance": item.acceptance,
                "obligations": list(item.obligations),
            }
            for item in study.work_items
        ],
        "messages": [
            {
                "id": message.id,
                "kind": message.kind,
                "about": message.about,
                "text": message.text,
                "refs": list(message.refs),
                "requires_response": message.requires_response,
            }
            for message in study.messages
        ],
        "next_actions": [
            {
                "owner": action.owner,
                "action": action.action,
                "input": action.input,
                "output": action.output,
            }
            for action in study.next_actions
        ],
    }


def _signature_row(signature: Signature, *, method: str) -> dict[str, Any]:
    row: dict[str, Any] = {
        "name": signature.name,
        "role": signature.role,
        "method": signature.method or method,
        "statement": signature.statement,
        "at": signature.at,
    }
    return row


def signatures_document(
    study: Study,
    coordination_hash: str,
    signed_documents: Mapping[str, str],
) -> dict[str, Any]:
    prepared = (
        None
        if study.prepared_by is None
        else _signature_row(study.prepared_by, method="engineer-pair")
    )
    checked = (
        None
        if study.checked_by is None
        else _signature_row(study.checked_by, method="engineer-pair")
    )
    extra = [_signature_row(signature, method="manual") for signature in study.extra_signatures]
    return {
        "schema": SCHEMA_SIGNATURES,
        "parent": _parent("coordination", coordination_hash),
        "prepared_by": prepared,
        "checked_by": checked,
        "signatures": extra,
        "signed_documents": dict(signed_documents),
        "scope_coverage_hash": canonical.hash_value(coverage(study)),
        "status": study.status,
        "note": "Recorded assertions, not cryptographic signatures.",
    }
