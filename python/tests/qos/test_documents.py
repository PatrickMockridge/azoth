"""The eight documents, their parent chain and the scope they cover."""

from __future__ import annotations

from pathlib import Path

import pytest
from qos_helpers import study_path as make_study_path

from azoth.qos import canonical
from azoth.qos.packet import Packet, build


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


def _packet(study_path: Path) -> Packet:
    return build(study_path, qos_commit="a" * 40)


def test_the_eight_documents_are_in_order(study_path: Path) -> None:
    packet = _packet(study_path)
    assert list(packet.documents) == [
        "study",
        "brief",
        "scope",
        "claims",
        "rgen-refs",
        "limits",
        "coordination",
        "signatures",
    ]
    parents = [
        record["parent"]["name"] if record["parent"] is not None else None
        for record in packet.documents.values()
    ]
    assert parents[1:] == [
        "study",
        "brief",
        "scope",
        "claims",
        "rgen-refs",
        "limits",
        "coordination",
    ]


def test_each_parent_names_the_previous_hash(study_path: Path) -> None:
    packet = _packet(study_path)
    order = list(packet.documents)
    for index in range(1, len(order)):
        parent = packet.documents[order[index]]["parent"]
        assert parent["hash"] == packet.hashes[order[index - 1]]


def test_the_scope_coverage_is_recomputed_from_its_obligations(study_path: Path) -> None:
    scope = _packet(study_path).documents["scope"]
    assert scope["coverage"] == {
        "total": 3,
        "with_evidence": 2,
        "pass": 2,
        "fail": 0,
        "blocked": 0,
        "dispensed": 1,
    }


def test_only_a_calculation_claim_carries_card_eos_and_state(study_path: Path) -> None:
    claims = _packet(study_path).documents["claims"]["claims"]
    calculation = [claim for claim in claims if claim["kind"] == "calculation"]
    review = [claim for claim in claims if claim["kind"] == "review"]
    assert calculation and all(
        claim["card"] and claim["eos"] and claim["state"] for claim in calculation
    )
    assert review and all("card" not in claim and "eos" not in claim for claim in review)


def test_the_signature_document_binds_the_documents_before_it(study_path: Path) -> None:
    packet = _packet(study_path)
    signatures = packet.documents["signatures"]
    assert signatures["prepared_by"]["role"] == "originator"
    assert signatures["checked_by"]["role"] == "checker"
    assert signatures["status"] == "signed"
    assert signatures["signed_documents"] == {
        name: packet.hashes[name] for name in packet.documents if name != "signatures"
    }
    assert len(signatures["signed_documents"]) == 7
    coverage = packet.documents["scope"]["coverage"]
    assert signatures["scope_coverage_hash"] == canonical.hash_value(coverage)


def test_the_limits_do_not_claim_a_verification_that_did_not_happen(study_path: Path) -> None:
    limits = _packet(study_path).documents["limits"]
    verification = limits["verification"]
    assert verification["packet"] == "verified_by_azoth_qos"
    assert verification["rgen_bundle"] == "absent"
    assert verification["rgen_claim"] == "not_checked"
    assert verification["on_chain"] == "not_checked"
    assert verification["qos_lemma"] == "not_published"
    assert verification["qos_anchor"] == "not_published"
    assert verification["identity_verified"] is False
