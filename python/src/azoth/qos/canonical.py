"""The bytes a q-os packet names, and the hash of those bytes.

This is the r-gen bridge's convention: sorted keys, no insignificant whitespace, UTF-8, no
NaN, and BLAKE2b-256 in lowercase hex. It is copied rather than imported because importing
``azoth.rgen`` pulls its dispatch and registry surface; a packet writer computes no physics
and should not need them. A parity test holds the two writers to the same bytes.

q-os's own event hashes are SHA-256. The two algorithms are named wherever a hash is
written and are never compared with each other.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any, Final

from .errors import CanonicalError

__all__ = ["HASH_ALGORITHM", "CanonicalError", "dumps", "hash_bytes", "hash_value", "load"]

#: The algorithm name written beside every hash the packet produces.
HASH_ALGORITHM: Final[str] = "blake2b-256"

_DIGEST_SIZE: Final[int] = 32


def dumps(value: Any) -> bytes:
    """Canonical JSON bytes.

    Sorted keys, no insignificant whitespace, UTF-8, and no NaN: a non-finite magnitude has
    no document form.
    """
    try:
        text = json.dumps(
            value,
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
            allow_nan=False,
        )
    except (TypeError, ValueError) as error:
        raise CanonicalError(f"not canonical JSON: {error}") from error
    return text.encode("utf-8")


def hash_bytes(data: bytes) -> str:
    """BLAKE2b-256 of bytes already written."""
    return hashlib.blake2b(data, digest_size=_DIGEST_SIZE).hexdigest()


def hash_value(value: Any) -> str:
    """BLAKE2b-256 of a value's canonical bytes."""
    return hash_bytes(dumps(value))


def _reject_constant(token: str) -> Any:
    raise CanonicalError(f"{token} is not JSON; a non-finite magnitude has no document form")


def load(path: Path) -> Any:
    """Read a JSON file, refusing the non-finite tokens ``json`` accepts by default."""
    return json.loads(path.read_text(encoding="utf-8"), parse_constant=_reject_constant)
