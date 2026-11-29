"""The version gate: every hand-written copy of the product version must agree."""

from __future__ import annotations

import json
import sys
from importlib import import_module
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
try:
    check_versions = import_module("check_versions")
finally:
    sys.path.pop(0)


def _write_json(path: Path, document: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(document), encoding="utf-8")


def _tree(tmp_path: Path, version: str = "0.1.0") -> Path:
    """A tree carrying every copy of the version the gate reads."""
    (tmp_path / "Cargo.toml").write_text(
        f'[workspace]\n[workspace.package]\nversion = "{version}"\n', encoding="utf-8"
    )
    (tmp_path / "pyproject.toml").write_text(
        f'[project]\nname = "azoth-engine"\nversion = "{version}"\n', encoding="utf-8"
    )
    package = tmp_path / "python" / "src" / "azoth"
    package.mkdir(parents=True)
    (package / "__init__.py").write_text(f'__version__ = "{version}"\n', encoding="utf-8")
    crate = tmp_path / "crates" / "azoth-core"
    crate.mkdir(parents=True)
    (crate / "Cargo.toml").write_text(
        '[package]\nname = "azoth-core"\nversion.workspace = true\n', encoding="utf-8"
    )
    _write_json(tmp_path / "ui" / "package.json", {"name": "azoth-ui", "version": version})
    _write_json(
        tmp_path / "ui" / "package-lock.json",
        {
            "name": "azoth-ui",
            "version": version,
            "lockfileVersion": 3,
            "packages": {"": {"name": "azoth-ui", "version": version}},
        },
    )
    _write_json(
        tmp_path / "agents" / "deepseek" / "plugin" / "package.json",
        {"name": "azoth-dsh-plugin", "version": version},
    )
    _write_json(
        tmp_path / "agents" / "deepseek" / "ui" / "package.json",
        {"name": "azoth-dsh-ui", "version": version},
    )
    (tmp_path / "lean").mkdir()
    (tmp_path / "lean" / "lakefile.toml").write_text(
        f'name = "azoth"\nversion = "{version}"\n', encoding="utf-8"
    )
    (tmp_path / "Cargo.lock").write_text(
        f'[[package]]\nname = "azoth-core"\nversion = "{version}"\n', encoding="utf-8"
    )
    (tmp_path / "uv.lock").write_text(
        f'[[package]]\nname = "azoth-engine"\nversion = "{version}"\n', encoding="utf-8"
    )
    return tmp_path


def test_an_agreeing_tree_has_no_problems(tmp_path: Path) -> None:
    assert check_versions.problems(_tree(tmp_path)) == []


@pytest.mark.parametrize(
    ("relative", "keys"),
    [
        ("ui/package.json", ("version",)),
        ("ui/package-lock.json", ("version",)),
        ("ui/package-lock.json", ("packages", "", "version")),
        ("agents/deepseek/plugin/package.json", ("version",)),
        ("agents/deepseek/ui/package.json", ("version",)),
    ],
)
def test_a_disagreeing_package_manifest_is_named(
    tmp_path: Path, relative: str, keys: tuple[str, ...]
) -> None:
    """The DSH Plugins surface reads the plugin manifests, so their copies are load-bearing."""
    root = _tree(tmp_path)
    path = root / relative
    document = json.loads(path.read_text(encoding="utf-8"))
    node = document
    for key in keys[:-1]:
        node = node[key]
    node[keys[-1]] = "0.0.9"
    path.write_text(json.dumps(document), encoding="utf-8")
    (problem,) = [item for item in check_versions.problems(root) if relative in item]
    assert "0.0.9" in problem and "0.1.0" in problem


def test_a_lock_that_pins_the_old_version_is_reported(tmp_path: Path) -> None:
    root = _tree(tmp_path)
    (root / "Cargo.lock").write_text(
        '[[package]]\nname = "azoth-core"\nversion = "0.0.9"\n', encoding="utf-8"
    )
    (root / "uv.lock").write_text(
        '[[package]]\nname = "azoth-engine"\nversion = "0.0.9"\n', encoding="utf-8"
    )
    problems = check_versions.problems(root)
    assert any("Cargo.lock" in problem and "0.0.9" in problem for problem in problems)
    assert any("uv.lock" in problem and "0.0.9" in problem for problem in problems)


def test_the_lean_package_takes_the_release_version(tmp_path: Path) -> None:
    root = _tree(tmp_path)
    (root / "lean" / "lakefile.toml").write_text(
        'name = "azoth"\nversion = "0.0.9"\n', encoding="utf-8"
    )
    (problem,) = check_versions.problems(root)
    assert "lean/lakefile.toml" in problem and "0.0.9" in problem


def test_a_manifest_with_no_version_is_reported(tmp_path: Path) -> None:
    root = _tree(tmp_path)
    _write_json(root / "ui" / "package.json", {"name": "azoth-ui"})
    (problem,) = check_versions.problems(root)
    assert "states no `version`" in problem


def test_the_shipped_tree_passes() -> None:
    assert check_versions.problems(check_versions.ROOT) == []
