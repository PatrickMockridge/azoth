"""The study descriptor: what it holds, and what it refuses by name."""

from __future__ import annotations

from pathlib import Path

import pytest
from qos_helpers import study_copy as copy_study
from qos_helpers import study_path as make_study_path

from azoth.qos.errors import SecretInPacket, StudyInvalid
from azoth.qos.study import load_study


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


@pytest.fixture
def study_copy(tmp_path: Path) -> Path:
    return copy_study(tmp_path)


def _load(study_copy: Path, old: str, new: str) -> None:
    text = study_copy.read_text(encoding="utf-8")
    assert old in text
    study_copy.write_text(text.replace(old, new), encoding="utf-8")


def test_the_fixture_loads_with_its_counts(study_path: Path) -> None:
    study = load_study(study_path)
    assert study.id == "qos-pump"
    assert study.status == "signed"
    assert len(study.roles) == 2
    assert len(study.obligations) == 3
    assert len(study.claims) == 3
    assert len(study.messages) == 4
    assert study.prepared_by is not None and study.checked_by is not None
    assert study.claims[0].card is not None
    assert study.claims[0].eos is not None
    assert study.claims[0].state == "base"


def test_an_unknown_schema_is_refused(study_copy: Path) -> None:
    _load(study_copy, 'schema = "azoth.qos-study-input/v1"', 'schema = "other"')
    with pytest.raises(StudyInvalid, match="schema"):
        load_study(study_copy)


def test_a_duplicate_claim_id_is_refused(study_copy: Path) -> None:
    _load(study_copy, 'id = "C02"', 'id = "C01"')
    with pytest.raises(StudyInvalid, match="duplicate"):
        load_study(study_copy)


def test_a_pass_obligation_must_name_its_claim(study_copy: Path) -> None:
    _load(study_copy, 'evidence = ["C01"]', 'evidence = ["C99"]')
    with pytest.raises(StudyInvalid, match="unknown claim"):
        load_study(study_copy)


def test_a_calculation_claim_must_name_its_card(study_copy: Path) -> None:
    _load(study_copy, 'card = "water at 20 C, 998 kg/m3"', 'card = ""')
    with pytest.raises(StudyInvalid, match="card"):
        load_study(study_copy)


def test_a_calculation_claim_must_name_its_state(study_copy: Path) -> None:
    _load(study_copy, 'state = "base"', 'state = ""')
    with pytest.raises(StudyInvalid, match="state"):
        load_study(study_copy)


def test_a_signed_study_needs_both_signatures(study_copy: Path) -> None:
    _load(study_copy, "[checked_by]", "[not_checked_by]")
    with pytest.raises(StudyInvalid, match="prepared_by and checked_by"):
        load_study(study_copy)


def test_a_signed_study_needs_every_obligation_pass_or_dispensed(study_copy: Path) -> None:
    _load(
        study_copy, 'verdict = "PASS"\nevidence = ["C01"]', 'verdict = "FAIL"\nevidence = ["C01"]'
    )
    with pytest.raises(StudyInvalid, match="PASS or DISPENSED"):
        load_study(study_copy)


def test_a_capability_token_is_refused(study_copy: Path) -> None:
    _load(study_copy, 'room_label = "qos-pump-review"', 'room_label = "cap:room:secret"')
    with pytest.raises(SecretInPacket, match="capability"):
        load_study(study_copy)


def test_a_secret_key_is_refused(study_copy: Path) -> None:
    with study_copy.open("a", encoding="utf-8") as handle:
        handle.write('\nroom_cap = "secret"\n')
    with pytest.raises(SecretInPacket, match="secret"):
        load_study(study_copy)


def test_a_path_may_not_leave_the_study(study_copy: Path) -> None:
    _load(study_copy, 'path = "report.md"', 'path = "../report.md"')
    with pytest.raises(StudyInvalid, match="inside the study"):
        load_study(study_copy)


def test_an_unknown_rgen_reference_is_refused(study_copy: Path) -> None:
    _load(
        study_copy,
        '[[claims.evidence]]\nkind = "document"\npath = "report.md"',
        '[[claims.evidence]]\nkind = "rgen"\nrgen_ref = "nope"',
    )
    with pytest.raises(StudyInvalid, match="unknown rgen reference"):
        load_study(study_copy)
