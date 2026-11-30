"""The r-gen reference check: bytes, anchors, metadata and the real bundle."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from qos_helpers import rgen_bundle as make_rgen_bundle

from azoth.qos import canonical
from azoth.qos.errors import RgenRefInvalid
from azoth.qos.rgen_ref import RgenBundle, inspect_bundle
from azoth.rgen import build as rgen_build
from azoth.rgen.__main__ import main as rgen_main


@pytest.fixture
def rgen_bundle(tmp_path: Path) -> Path:
    return make_rgen_bundle(tmp_path)


def _inspect(path: Path, *, calc_id: str | None = "eos.antoine_vapor_pressure") -> RgenBundle:
    return inspect_bundle(
        path,
        id="antoine",
        path=str(path),
        role="cross-check",
        note="scalar cross-check",
        expected_calc_id=calc_id,
    )


def test_a_synthetic_bundle_is_read_and_recorded(rgen_bundle: Path) -> None:
    bundle = _inspect(rgen_bundle)
    document = bundle.to_document()
    assert document["schema"] == "azoth.rgen-bundle/v1"
    assert document["calc_id"] == "eos.antoine_vapor_pressure"
    assert document["quantity"] == {"unit": "validated-cases", "value": 5}
    assert len(document["anchors"]) == 7
    assert document["manifest"]["algorithm"] == "blake2b-256"


def test_a_tampered_document_fails(rgen_bundle: Path) -> None:
    path = rgen_bundle / "documents" / "statement.json"
    path.write_bytes(path.read_bytes() + b" ")
    with pytest.raises(RgenRefInvalid, match="hashes"):
        _inspect(rgen_bundle)


def test_a_tampered_payload_fails(rgen_bundle: Path) -> None:
    path = rgen_bundle / "payloads" / "claim.json"
    value = json.loads(path.read_text(encoding="utf-8"))
    value["quantity"] = 99
    path.write_bytes(canonical.dumps(value))
    with pytest.raises(RgenRefInvalid, match=r"payloads\.claim"):
        _inspect(rgen_bundle)


def test_a_tampered_anchor_fails(rgen_bundle: Path) -> None:
    path = rgen_bundle / "payloads" / "anchors.json"
    anchors = json.loads(path.read_text(encoding="utf-8"))
    anchors[2]["parentHash"] = "0" * 64
    path.write_bytes(canonical.dumps(anchors))
    manifest_path = rgen_bundle / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["payloads"]["anchors"] = canonical.hash_value(anchors)
    manifest_path.write_bytes(canonical.dumps(manifest))
    with pytest.raises(RgenRefInvalid, match="parentHash"):
        _inspect(rgen_bundle)


def test_a_bundle_for_another_calc_is_refused(rgen_bundle: Path) -> None:
    with pytest.raises(RgenRefInvalid, match="not the declared"):
        _inspect(rgen_bundle, calc_id="eos.other")


def test_an_unknown_role_is_refused(rgen_bundle: Path) -> None:
    with pytest.raises(RgenRefInvalid, match="role"):
        inspect_bundle(
            rgen_bundle,
            id="antoine",
            path=str(rgen_bundle),
            role="untrusted",
            note="",
            expected_calc_id=None,
        )


@pytest.mark.requires_rust
def test_the_real_r_gen_bundle_agrees_with_its_own_verifier(tmp_path: Path) -> None:
    bundle = rgen_build(
        "eos.antoine_vapor_pressure",
        {
            "A": 5.23243,
            "B": 891.0098,
            "C": 332.0975,
            "D": 0.0,
            "E": 0.0,
            "form": "pow10",
            "Tc": 190.56,
            "Pc": 4_599_000.0,
            "T": 150.0,
        },
        project="azoth-demo",
        jurisdiction="US-TX",
    )
    out = tmp_path / "rgen"
    bundle.write(out)
    assert rgen_main(["verify", "--dir", str(out)]) == 0
    inspected = _inspect(out)
    assert inspected.to_document()["manifest"] == {
        "algorithm": "blake2b-256",
        "hash": canonical.hash_bytes((out / "manifest.json").read_bytes()),
    }
