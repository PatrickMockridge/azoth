"""What this port does not carry, as a lookup rather than a sentence.

The reactions namespace's mirror of ``azoth.process.reference._unported``: a spec's
``[[unported]]`` rows are carried in :mod:`azoth._models_gen`, a call site names its row by
key, and ``tools/check_unported.py`` holds the two languages to the declaration.
"""

from __future__ import annotations

from typing import Any

from azoth import _models_gen
from azoth.core.errors import InvalidInputError


def key_of(row: dict[str, Any]) -> str:
    parameter = str(row["parameter"])
    if "value" in row:
        return f"{parameter}={row['value']}"
    conditions = sorted(f"{c['parameter']}={c['value']}" for c in row["when"])
    return f"{parameter}@{'&'.join(conditions)}"


def rows() -> dict[str, dict[str, Any]]:
    return {key_of(row): row for model in _models_gen.MODELS for row in model.get("unported", ())}


def parameter_of(key: str) -> str:
    return key.replace("@", "=").split("=", 1)[0]


def refuse(key: str) -> InvalidInputError:
    parameter = parameter_of(key)
    row = rows().get(key)
    if row is None:
        return InvalidInputError(
            parameter,
            f"`{key}` is refused, and no `[[unported]]` row declares it. A refusal is a claim "
            "about the declaration, so it belongs in the `[[unported]]` array of the spec "
            "that carries this input.",
        )
    close = f"`{row['class']}` is the class that would close it"
    measured = "" if not row.get("capture") else f" `{row['capture']}` measures what it does."
    return InvalidInputError(parameter, f"`{key}` is not ported: {close}.{measured}")
