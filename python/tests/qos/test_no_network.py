"""Building and verifying a packet opens no socket."""

from __future__ import annotations

import socket
from pathlib import Path

import pytest
from qos_helpers import study_path as make_study_path

from azoth.qos.packet import build
from azoth.qos.verify import verify_packet


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


def test_the_packet_path_opens_no_socket(
    study_path: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def refuse(*args: object, **kwargs: object) -> object:
        raise AssertionError("the packet path opened a socket")

    monkeypatch.setattr(socket, "socket", refuse)
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    assert verify_packet(out).ok
