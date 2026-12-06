"""The agent index: every id joined to its purpose, verification and covering skill.

The index is generated, so these tests pin the properties that make it a map rather than a
list: every spec appears exactly once, the Python projection and the TOML agree, the group
and namespace maps cover the tree, and the hand-authored selection table names only real
ids, namespaces and skills.
"""

from __future__ import annotations

import importlib
import subprocess
import sys
import tomllib
from pathlib import Path
from types import ModuleType
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
TOOLS = REPO_ROOT / "tools"
INDEX_FILE = REPO_ROOT / "agents" / "index.toml"


def generator() -> ModuleType:
    """`tools/gen_agent_index.py`, imported by name - the tools are not a package."""
    sys.path.insert(0, str(TOOLS))
    try:
        return importlib.import_module("gen_agent_index")
    finally:
        sys.path.pop(0)


def spec_ids() -> set[str]:
    ids: set[str] = set()
    for tree in ("specs/calcs", "specs/models"):
        for path in sorted((REPO_ROOT / tree).rglob("*.toml")):
            ids.add(tomllib.loads(path.read_text(encoding="utf-8"))["id"])
    return ids


def index_rows() -> dict[str, dict[str, Any]]:
    document = tomllib.loads(INDEX_FILE.read_text(encoding="utf-8"))
    return {str(row["id"]): row for row in document["id"]}


def test_every_spec_id_is_indexed_exactly_once() -> None:
    ids = [str(row["id"]) for row in tomllib.loads(INDEX_FILE.read_text())["id"]]

    assert len(ids) == len(set(ids)), "an id appears twice in agents/index.toml"
    assert set(ids) == spec_ids()


def test_the_python_projection_matches_the_toml() -> None:
    from azoth._agent_index_gen import INDEX

    rows = index_rows()
    assert set(INDEX) == set(rows)
    for calc_id, row in rows.items():
        for key in (
            "name",
            "kind",
            "namespace",
            "summary",
            "summary_source",
            "verification",
            "source_standard",
            "group",
            "lead",
            "skills",
        ):
            assert INDEX[calc_id][key] == row[key], f"{calc_id}: {key} disagrees"


def test_every_id_has_a_verification_status() -> None:
    sys.path.insert(0, str(TOOLS))
    try:
        provenance = importlib.import_module("provenance")
    finally:
        sys.path.pop(0)
    allowed = set(provenance.VERIFICATION_STATUSES)
    for calc_id, row in index_rows().items():
        assert row["verification"] in allowed, f"{calc_id}: {row['verification']!r}"


def test_a_model_without_a_summary_falls_back_to_its_name() -> None:
    for calc_id, row in index_rows().items():
        if row["summary_source"] == "name":
            assert row["summary"] == row["name"], calc_id
        else:
            assert row["summary_source"] == "spec"
            assert str(row["summary"]).strip(), calc_id


def test_every_namespace_and_group_is_mapped() -> None:
    hierarchy = tomllib.loads(
        (REPO_ROOT / "agents" / "deepseek" / "harness.toml").read_text(encoding="utf-8")
    )["hierarchy"]
    namespace_map = hierarchy["namespaces"]
    groups = hierarchy["groups"]

    assert set(namespace_map) == {calc_id.split(".")[0] for calc_id in spec_ids()}
    assert set(namespace_map.values()) <= set(groups)
    for calc_id, row in index_rows().items():
        expected = namespace_map[row["namespace"]]
        assert row["group"] == expected, calc_id
        assert row["lead"] == f"azoth-lead-{expected}", calc_id


def test_every_selection_reference_resolves() -> None:
    selection = tomllib.loads((REPO_ROOT / "agents" / "selection.toml").read_text(encoding="utf-8"))
    skill_names = {
        str(entry["name"])
        for entry in tomllib.loads((REPO_ROOT / "skills.toml").read_text(encoding="utf-8"))["skill"]
    }
    ids = spec_ids()
    namespaces = {calc_id.split(".")[0] for calc_id in ids}

    for family in selection["family"]:
        assert set(family["primary"]) <= ids, family["situation"]
        assert set(family["namespaces"]) <= namespaces, family["situation"]
        assert set(family["skills"]) <= skill_names, family["situation"]


def test_the_index_and_pages_are_current() -> None:
    result = subprocess.run(
        [sys.executable, str(TOOLS / "gen_agent_index.py"), "--check"],
        capture_output=True,
        text=True,
        check=False,
    )

    assert result.returncode == 0, (
        "the agent index is stale - run `python tools/gen_agent_index.py`\n"
        f"{result.stdout}{result.stderr}"
    )


def test_the_two_pages_are_in_the_book() -> None:
    summary = (REPO_ROOT / "docs" / "src" / "SUMMARY.md").read_text(encoding="utf-8")

    assert "choosing-a-calculation.md" in summary
    assert "calculation-index.md" in summary
