"""A small TOML writer for documents azoth produces in Python.

The standard library reads TOML but does not write it. This writer covers the
shape of the documents azoth writes: scalars, arrays, nested tables and arrays
of tables. It refuses a value it cannot state rather than writing something
ambiguous.
"""

from __future__ import annotations

import json
import math
import re
from typing import Any

_BARE_KEY = re.compile(r"^[A-Za-z0-9_-]+$")


def _key(name: str) -> str:
    return name if _BARE_KEY.match(name) else json.dumps(name)


def _scalar(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if not math.isfinite(value):
            raise ValueError(f"a TOML number must be finite, not {value!r}")
        return repr(value)
    raise TypeError(f"cannot write {type(value).__name__} as a TOML scalar")


def _inline(value: Any) -> str:
    if isinstance(value, (list, tuple)):
        return "[" + ", ".join(_inline(item) for item in value) + "]"
    if isinstance(value, dict):
        return "{" + ", ".join(f"{_key(k)} = {_inline(v)}" for k, v in value.items()) + "}"
    return _scalar(value)


def dumps(document: dict[str, Any]) -> str:
    """The document as TOML, with tables after the scalars that open them."""
    lines: list[str] = []
    _table(document, lines, prefix=[])
    return "\n".join(lines).rstrip() + "\n"


def _table(document: dict[str, Any], lines: list[str], prefix: list[str]) -> None:
    tables: list[tuple[str, Any]] = []
    arrays: list[tuple[str, list[Any]]] = []
    for key, value in document.items():
        if value is None:
            continue
        if isinstance(value, dict):
            tables.append((key, value))
        elif isinstance(value, list) and value and all(isinstance(item, dict) for item in value):
            arrays.append((key, value))
        else:
            lines.append(f"{_key(key)} = {_inline(value)}")
    for key, value in tables:
        if lines and lines[-1] != "":
            lines.append("")
        path = [*prefix, _key(key)]
        lines.append(f"[{'.'.join(path)}]")
        _table(value, lines, prefix=path)
    for key, rows in arrays:
        path = [*prefix, _key(key)]
        for row in rows:
            if lines and lines[-1] != "":
                lines.append("")
            lines.append(f"[[{'.'.join(path)}]]")
            _table(row, lines, prefix=path)
