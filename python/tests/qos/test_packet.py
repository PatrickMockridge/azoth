"""The packet writer: exact bytes, reproducibility, tamper detection and refusals."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from qos_helpers import study_copy as copy_study
from qos_helpers import study_path as make_study_path

from azoth.qos import canonical
from azoth.qos.errors import PacketRefused
from azoth.qos.packet import build
from azoth.qos.verify import verify_packet


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


@pytest.fixture
def study_copy(tmp_path: Path) -> Path:
    return copy_study(tmp_path)


def test_the_packet_is_byte_reproducible(study_path: Path) -> None:
    first = build(study_path, qos_commit="a" * 40)
    second = build(study_path, qos_commit="a" * 40)
    for name in first.documents:
        assert canonical.dumps(first.documents[name]) == canonical.dumps(second.documents[name])
    assert first.chat_jsonl == second.chat_jsonl
    assert first.chat_text == second.chat_text
    assert canonical.dumps(first.manifest) == canonical.dumps(second.manifest)


def test_the_write_round_trip_verifies(study_path: Path, tmp_path: Path) -> None:
    packet = build(study_path, qos_commit="a" * 40)
    out = tmp_path / "packet"
    packet.write(out)
    report = verify_packet(out)
    assert report.ok, report.problems
    assert report.documents == 8
    assert report.payloads == 2
    assert report.packet_hash == packet.manifest["packet_hash"]
    assert (out / "manifest.json").is_file()
    assert (out / "inputs.json").is_file()
    assert (out / "payloads" / "chat.jsonl").is_file()


def test_a_tampered_document_fails(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    path = out / "documents" / "claims.json"
    path.write_bytes(path.read_bytes() + b" ")
    report = verify_packet(out)
    assert not report.ok
    assert any("documents.claims" in problem for problem in report.problems)


def test_a_tampered_manifest_fails(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
    manifest["packet_hash"] = "0" * 64
    (out / "manifest.json").write_bytes(canonical.dumps(manifest))
    report = verify_packet(out)
    assert not report.ok
    assert any("packet_hash" in problem for problem in report.problems)


def test_a_non_empty_output_is_refused_without_force(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    out.mkdir()
    (out / "keep.txt").write_text("x", encoding="utf-8")
    packet = build(study_path, qos_commit="a" * 40)
    with pytest.raises(PacketRefused, match="not empty"):
        packet.write(out)
    packet.write(out, force=True)
    assert verify_packet(out).ok


def test_a_missing_rgen_bundle_is_refused(study_copy: Path) -> None:
    with study_copy.open("a", encoding="utf-8") as handle:
        handle.write(
            '\n[[rgen]]\nid = "antoine"\npath = "missing"\nrole = "cross-check"\n'
            'note = ""\ncalc_id = "eos.antoine_vapor_pressure"\n'
        )
    with pytest.raises(PacketRefused, match="not a directory"):
        build(study_copy, qos_commit="a" * 40)


def test_an_unknown_rgen_override_is_refused(study_path: Path, tmp_path: Path) -> None:
    with pytest.raises(PacketRefused, match="does not declare"):
        build(study_path, rgen_paths={"nope": str(tmp_path)}, qos_commit="a" * 40)
