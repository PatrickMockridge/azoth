"""`tools/check_extensions.py` refuses an unbounded explicit extension."""

from __future__ import annotations

import importlib.util
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast

ROOT = Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location(
    "check_extensions", ROOT / "tools" / "check_extensions.py"
)
assert _spec and _spec.loader
check_extensions = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = check_extensions
_spec.loader.exec_module(check_extensions)
check_root = cast("Callable[[Path], list[str]]", check_extensions.check)


def _valid_tree(tmp_path: Path) -> Path:
    root = tmp_path
    (root / "specs" / "extensions").mkdir(parents=True)
    (root / "specs" / "models" / "eos").mkdir(parents=True)
    (root / "specs" / "models" / "eos" / "registered.toml").write_text(
        'id = "eos.registered"\n', encoding="utf-8"
    )
    (root / "extensions").mkdir()
    (root / "extensions" / "implementation.py").write_text(
        "from azoth.ext import reference_route\n", encoding="utf-8"
    )
    (root / "extensions" / "reference_route.py").write_text(
        "from azoth.eos.reference import helper\n", encoding="utf-8"
    )
    (root / "extensions" / "evidence.txt").write_text("evidence\n", encoding="utf-8")
    (root / "extensions" / "provenance.py").write_text(
        '"""application-extension not a NeqSim port; not a registered azoth calculation"""\n',
        encoding="utf-8",
    )
    (root / "extensions" / "provenance.rs").write_text(
        "// application-extension not a NeqSim port; not a registered azoth calculation\n",
        encoding="utf-8",
    )
    (root / "specs" / "extensions" / "example.toml").write_text(
        """\
schema = "azoth.extension/1"
id = "example.extension"
name = "Example"
kind = "explicit-extension"
status = "accepted"
port_status = "not a NeqSim port; not a registered azoth calculation"
summary = "An example extension."
method_references = ["A method."]
registered_calculations = ["eos.registered"]
implementation_paths = ["extensions/implementation.py"]
evidence = ["extensions/evidence.txt"]
limits = ["A limit."]
provenance_rust = "extensions/provenance.rs"
provenance_python = "extensions/provenance.py"
implementation_python = "azoth.ext"
reference_route_python = "extensions/reference_route.py"
allowed_reference_imports = ["azoth.eos.reference"]
""",
        encoding="utf-8",
    )
    return root


def test_a_complete_extension_record_passes(tmp_path: Path) -> None:
    assert check_root(_valid_tree(tmp_path)) == []


def test_a_record_missing_its_limits_is_refused(tmp_path: Path) -> None:
    root = _valid_tree(tmp_path)
    path = root / "specs" / "extensions" / "example.toml"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace('limits = ["A limit."]\n', ""), encoding="utf-8")
    problems = check_root(root)
    assert any("missing `limits`" in problem for problem in problems)


def test_a_registered_calculation_without_a_spec_is_refused(tmp_path: Path) -> None:
    root = _valid_tree(tmp_path)
    path = root / "specs" / "extensions" / "example.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace('"eos.registered"', '"eos.missing"'),
        encoding="utf-8",
    )
    problems = check_root(root)
    assert any(
        "registered calculation 'eos.missing' has no spec" in problem for problem in problems
    )


def test_a_private_import_outside_the_reference_route_is_refused(tmp_path: Path) -> None:
    root = _valid_tree(tmp_path)
    implementation = root / "extensions" / "implementation.py"
    implementation.write_text(
        "from azoth.eos.reference import helper\nfrom azoth.ext import reference_route\n",
        encoding="utf-8",
    )
    problems = check_root(root)
    assert any("imports private kernel" in problem for problem in problems)


def test_the_tree_passes() -> None:
    assert check_root(ROOT) == []
