"""The chat payload is one q-os envelope per message and nothing else."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from qos_helpers import study_path as make_study_path

from azoth.qos.errors import PacketRefused
from azoth.qos.packet import build
from azoth.qos.render import MAX_CHAT_BYTES, message_text
from azoth.qos.study import Message, load_study


@pytest.fixture
def study_path() -> Path:
    return make_study_path()


def test_each_message_is_a_chat_envelope(study_path: Path) -> None:
    packet = build(study_path, qos_commit="a" * 40)
    lines = packet.chat_jsonl.splitlines()
    assert len(lines) == 4
    for line in lines:
        value = json.loads(line)
        assert value["kind"] == "chat"
        assert "qos-relay/1 " in value["text"]


def test_the_relay_marker_carries_the_packet_hash(study_path: Path) -> None:
    packet = build(study_path, qos_commit="a" * 40)
    first = json.loads(packet.chat_jsonl.splitlines()[0])
    relay = json.loads(first["text"].split("qos-relay/1 ", 1)[1])
    assert relay["schema"] == "qos-relay/1"
    assert relay["packet"] == "qos-pump"
    assert relay["packet_hash"] == packet.manifest["packet_hash"]
    assert relay["msg"] == "M01"


def test_chat_txt_is_the_same_text_one_per_line(study_path: Path) -> None:
    packet = build(study_path, qos_commit="a" * 40)
    jsonl = [json.loads(line)["text"] for line in packet.chat_jsonl.splitlines()]
    assert packet.chat_text.decode("utf-8").splitlines() == jsonl
    assert all("qos-relay/1 " in line for line in jsonl)


def test_no_lemma_or_anchor_payload_is_written(study_path: Path, tmp_path: Path) -> None:
    out = tmp_path / "packet"
    build(study_path, qos_commit="a" * 40).write(out)
    assert not (out / "payloads" / "lemma.json").exists()
    assert not (out / "payloads" / "anchor.json").exists()


def test_a_capability_token_in_a_message_is_refused(study_path: Path) -> None:
    study = load_study(study_path)
    message = Message(
        id="M99",
        kind="announce",
        about="packet",
        text="join cap:room:secret",
        refs=(),
        requires_response=False,
    )
    with pytest.raises(PacketRefused, match="capability"):
        message_text(study, message, "0" * 64)


def test_an_overlong_message_is_refused(study_path: Path) -> None:
    study = load_study(study_path)
    message = Message(
        id="M99",
        kind="announce",
        about="packet",
        text="x" * MAX_CHAT_BYTES,
        refs=(),
        requires_response=False,
    )
    with pytest.raises(PacketRefused, match="longer than"):
        message_text(study, message, "0" * 64)
