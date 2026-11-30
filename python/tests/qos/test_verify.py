"""Verification: bytes, coverage, signatures, r-gen references and levels."""

from __future__ import annotations

from pathlib import Path

import pytest
from qos_helpers import rgen_bundle as make_rgen_bundle
from qos_helpers import study_copy as copy_study
from qos_helpers import study_path as make_study_path

from azoth.qos.packet import build
from azoth.qos.verify import verify_packet


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


@pytest.fixture
def study_copy(tmp_path: Path) -> Path:
    return copy_study(tmp_path)


@pytest.fixture
def rgen_bundle(tmp_path: Path) -> Path:
    return make_rgen_bundle(tmp_path)


def test_a_written_packet_verifies_with_its_levels(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    report = verify_packet(out)
    assert report.ok
    assert report.levels["packet"] == "verified_by_azoth_qos"
    assert report.levels["rgen_bundle"] == "absent"
    assert report.levels["rgen_claim"] == "not_checked"
    assert report.levels["on_chain"] == "not_checked"
    assert report.levels["qos_lemma"] == "not_published"
    assert report.levels["qos_anchor"] == "not_published"
    assert report.levels["identity_verified"] == "false"


def test_a_tampered_packet_is_unverified(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    path = out / "documents" / "scope.json"
    path.write_bytes(path.read_bytes() + b" ")
    report = verify_packet(out)
    assert not report.ok
    assert report.levels["packet"] == "unverified"


def test_an_rgen_bundle_is_verified_by_bytes(
    study_copy: Path, rgen_bundle: Path, tmp_path: Path
) -> None:
    with study_copy.open("a", encoding="utf-8") as handle:
        handle.write(
            f'\n[[rgen]]\nid = "antoine"\npath = "{rgen_bundle}"\n'
            'role = "cross-check"\nnote = "scalar"\n'
            'calc_id = "eos.antoine_vapor_pressure"\n'
        )
    out = tmp_path / "packet"
    build(
        study_copy,
        rgen_paths={"antoine": str(rgen_bundle)},
        qos_commit="a" * 40,
    ).write(out)
    report = verify_packet(out, {"antoine": str(rgen_bundle)})
    assert report.ok, report.problems
    assert report.rgen_bundles == 1
    assert report.levels["rgen_bundle"] == "verified_bytes"


def test_a_missing_bundle_override_is_a_problem(
    study_copy: Path, rgen_bundle: Path, tmp_path: Path
) -> None:
    with study_copy.open("a", encoding="utf-8") as handle:
        handle.write(
            f'\n[[rgen]]\nid = "antoine"\npath = "{rgen_bundle}"\n'
            'role = "cross-check"\nnote = "scalar"\n'
            'calc_id = "eos.antoine_vapor_pressure"\n'
        )
    out = tmp_path / "packet"
    build(study_copy, qos_commit="a" * 40).write(out)
    report = verify_packet(out)
    assert not report.ok
    assert any("rgen-refs.antoine" in problem for problem in report.problems)


def test_verification_does_not_write(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    before = {path.relative_to(out) for path in out.rglob("*") if path.is_file()}
    verify_packet(out)
    after = {path.relative_to(out) for path in out.rglob("*") if path.is_file()}
    assert before == after
