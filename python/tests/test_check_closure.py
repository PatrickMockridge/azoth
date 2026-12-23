"""`tools/check_closure.py` refuses a closure-critical spec without a declaration."""

from __future__ import annotations

import importlib.util
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast

ROOT = Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location("check_closure", ROOT / "tools" / "check_closure.py")
assert _spec and _spec.loader
check_closure = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = check_closure
_spec.loader.exec_module(check_closure)
check_root = cast("Callable[[Path], tuple[int, list[str]]]", check_closure.check_root)

VALID = """\
id = "extensions.example"
closure_critical = true

[closure]
schema = "azoth.closure/1"
variables = ["x", "y"]
equations = ["F0", "F1"]
declared_dof = 0
directions = ["tp"]
certificate = "required"
"""


def _tree(tmp_path: Path, text: str) -> Path:
    directory = tmp_path / "specs" / "extensions"
    directory.mkdir(parents=True)
    (directory / "example.toml").write_text(text, encoding="utf-8")
    return tmp_path


def test_a_declared_closure_passes(tmp_path: Path) -> None:
    checked, problems = check_root(_tree(tmp_path, VALID))
    assert checked == 1
    assert problems == []


def test_a_critical_spec_without_a_closure_block_is_refused(tmp_path: Path) -> None:
    text = 'id = "extensions.example"\nclosure_critical = true\n'
    checked, problems = check_root(_tree(tmp_path, text))
    assert checked == 1
    assert any("requires a `[closure]` table" in problem for problem in problems)


def test_missing_and_empty_fields_are_refused(tmp_path: Path) -> None:
    text = """\
id = "extensions.example"
closure_critical = true

[closure]
schema = "azoth.closure/1"
variables = []
declared_dof = -1
directions = ["tp"]
certificate = "optional"
"""
    _, problems = check_root(_tree(tmp_path, text))
    joined = "\n".join(problems)
    assert "is missing `equations`" in joined
    assert "`closure.variables` must be a non-empty list" in joined
    assert "`closure.declared_dof` must be a non-negative integer" in joined
    assert "`closure.certificate` must be `required`" in joined


def test_a_closure_block_on_a_normal_spec_is_refused(tmp_path: Path) -> None:
    text = """\
id = "extensions.example"

[closure]
schema = "azoth.closure/1"
"""
    _, problems = check_root(_tree(tmp_path, text))
    assert any("does not declare `closure_critical = true`" in problem for problem in problems)


def test_the_tree_passes() -> None:
    _, problems = check_root(ROOT)
    assert problems == []
