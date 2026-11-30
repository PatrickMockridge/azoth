"""The CLI: exit codes and the flags that are deliberately absent."""

from __future__ import annotations

from pathlib import Path

import pytest
from qos_helpers import study_path as make_study_path

from azoth.qos.__main__ import main


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


def test_packet_then_verify_succeeds(
    study_path: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    out = tmp_path / "packet"
    assert (
        main(
            [
                "packet",
                "--study",
                str(study_path),
                "--out",
                str(out),
                "--qos-commit",
                "a" * 40,
            ]
        )
        == 0
    )
    assert "qos-pump" in capsys.readouterr().out
    assert main(["verify", "--packet", str(out)]) == 0
    assert "verified" in capsys.readouterr().out


def test_json_prints_the_manifest(
    study_path: Path, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    out = tmp_path / "packet"
    assert (
        main(
            [
                "packet",
                "--study",
                str(study_path),
                "--out",
                str(out),
                "--qos-commit",
                "a" * 40,
                "--json",
            ]
        )
        == 0
    )
    assert '"schema": "azoth.qos-packet/v1"' in capsys.readouterr().out


def test_a_non_empty_output_is_exit_two(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    out.mkdir()
    (out / "keep.txt").write_text("x", encoding="utf-8")
    assert (
        main(
            [
                "packet",
                "--study",
                str(study_path),
                "--out",
                str(out),
                "--qos-commit",
                "a" * 40,
            ]
        )
        == 2
    )


def test_a_tampered_packet_is_exit_one(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    assert (
        main(
            [
                "packet",
                "--study",
                str(study_path),
                "--out",
                str(out),
                "--qos-commit",
                "a" * 40,
            ]
        )
        == 0
    )
    path = out / "documents" / "study.json"
    path.write_bytes(path.read_bytes() + b" ")
    assert main(["verify", "--packet", str(out)]) == 1


def test_the_cli_has_no_room_capability_flag(study_path: Path, tmp_path: Path) -> None:
    with pytest.raises(SystemExit) as raised:
        main(
            [
                "packet",
                "--study",
                str(study_path),
                "--out",
                str(tmp_path / "packet"),
                "--room",
                "cap:room:secret",
            ]
        )
    assert raised.value.code == 2
