"""The packet writer imports neither q-os nor a network or process client."""

from __future__ import annotations

import ast
from pathlib import Path

PACKAGE = Path(__file__).resolve().parents[2] / "src" / "azoth" / "qos"

_ALLOWED = {
    "__future__",
    "argparse",
    "collections",
    "dataclasses",
    "hashlib",
    "json",
    "pathlib",
    "platform",
    "re",
    "sys",
    "tomllib",
    "typing",
    "azoth",
}
_FORBIDDEN = {
    "http",
    "requests",
    "socket",
    "subprocess",
    "urllib",
    "websockets",
    "quantum",
    "qos",
}


def _imports(path: Path) -> set[str]:
    tree = ast.parse(path.read_text(encoding="utf-8"))
    found: set[str] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            found.update(alias.name.split(".", 1)[0] for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
            found.add(node.module.split(".", 1)[0])
    return found


def test_every_module_is_stdlib_or_azoth() -> None:
    for path in PACKAGE.glob("*.py"):
        imports = _imports(path)
        assert imports <= _ALLOWED, f"{path.name} imports {sorted(imports - _ALLOWED)}"


def test_no_network_process_or_qos_import() -> None:
    for path in PACKAGE.glob("*.py"):
        assert not (_imports(path) & _FORBIDDEN), path.name
