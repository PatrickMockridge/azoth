"""Render the coordination messages as q-os chat.

A q-os room has one structured carrier: ``{kind: "chat", text}``. This module writes that
carrier and nothing else. The machine-readable part is ``qos-relay/1`` inside the chat text,
an application envelope, not a ``qos.event/1`` type. No lemma, ballot or anchor is written:
those are q-os's own events and need q-os's own reducer and hashes.
"""

from __future__ import annotations

from typing import Any, Final

from . import canonical
from .errors import PacketRefused
from .study import Message, Study

__all__ = ["MAX_CHAT_BYTES", "message_text", "render_chat"]

MAX_CHAT_BYTES: Final[int] = 4096
_RELAY_SCHEMA: Final[str] = "qos-relay/1"


def message_text(study: Study, message: Message, packet_hash: str) -> str:
    """One chat line: a human sentence followed by the relay envelope."""
    relay: dict[str, Any] = {
        "schema": _RELAY_SCHEMA,
        "packet": study.id,
        "packet_hash": packet_hash,
        "msg": message.id,
        "kind": message.kind,
        "refs": list(message.refs),
        "requires_response": message.requires_response,
        "text": message.text,
    }
    line = (
        f"[{study.id} {message.id} {message.kind}] {message.text} "
        f"{_RELAY_SCHEMA} {canonical.dumps(relay).decode('utf-8')}"
    )
    if "cap:" in line.lower():
        raise PacketRefused(f"{message.id}: a capability token must not enter a chat payload")
    if len(line.encode("utf-8")) > MAX_CHAT_BYTES:
        raise PacketRefused(f"{message.id}: the chat line is longer than {MAX_CHAT_BYTES} bytes")
    return line


def render_chat(study: Study, packet_hash: str) -> tuple[bytes, bytes]:
    """The exact chat envelopes and the text lines for ``qos-cli -m``."""
    lines = [message_text(study, message, packet_hash) for message in study.messages]
    jsonl = b"".join(canonical.dumps({"kind": "chat", "text": line}) + b"\n" for line in lines)
    text = b"".join(line.encode("utf-8") + b"\n" for line in lines)
    return jsonl, text
