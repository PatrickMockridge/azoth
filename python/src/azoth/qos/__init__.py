"""Write a q-os coordination packet for an engineering study.

The packet is a producer, not a q-os client: it has no dependency on quantum-os, opens no
socket, writes no chain and never handles a room capability. It turns a study descriptor and
local evidence into canonical documents, chat-ready q-os messages, scope coverage, claims
that name their card and EOS, signatures over the documents, and references to r-gen bundles
whose bytes it re-hashes.

Typical use::

    from azoth.qos import build

    packet = build(
        Path("case-studies/qos-pump/study.toml"),
        rgen_paths={"antoine": "artifacts/rgen/antoine"},
        qos_commit="<q-os commit>",
    )
    packet.write(Path("artifacts/qos/qos-pump"))
"""

from __future__ import annotations

from .errors import (
    CanonicalError,
    PacketRefused,
    QosError,
    RgenRefInvalid,
    SecretInPacket,
    StudyInvalid,
)
from .packet import Packet, build, verify
from .verify import VerifyReport

__all__ = [
    "CanonicalError",
    "Packet",
    "PacketRefused",
    "QosError",
    "RgenRefInvalid",
    "SecretInPacket",
    "StudyInvalid",
    "VerifyReport",
    "build",
    "verify",
]
