"""The named refusals of the q-os packet writer.

Each refusal says what was refused and why. A packet is evidence, so a malformed study, a
secret, an unsigned "signed" study, a bundle whose bytes do not match its record and a
payload that cannot be rendered are all refused before a file is written.
"""

from __future__ import annotations


class QosError(ValueError):
    """A q-os packet that cannot be built or verified."""


class PacketRefused(QosError):
    """A packet that cannot be assembled, with the reason named."""


class StudyInvalid(QosError):
    """A study that does not satisfy the declared schema."""


class SecretInPacket(StudyInvalid):
    """A bearer capability or secret that must not enter a packet."""


class RgenRefInvalid(QosError):
    """An r-gen bundle whose bytes or records do not hold."""


class CanonicalError(QosError):
    """A value that has no canonical document form."""
