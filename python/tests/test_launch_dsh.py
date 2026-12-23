"""The DeepSeek Harness launcher's generated overlay and read-only check.

The launcher is the one place DSH-specific configuration is written, so these tests hold
the pieces that can be checked without DSH: the overlay rows, the skill export and its
manifest, the runtime-version gate, and a check that does not touch the tree. The real
boot is `tools/verify_dsh_ui.py`, which the `dsh-e2e` CI job runs against the installed
runtime.
"""

from __future__ import annotations

import json
import re
import sys
import tomllib
from pathlib import Path
from typing import Any, cast
from urllib.parse import urlparse

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import launch_dsh  # type: ignore[import-not-found]  # noqa: E402


def _root(tmp_path: Path) -> Path:
    """A checkout-shaped tree with one catalog skill and the harness assets."""
    root = tmp_path / "repo"
    (root / "python" / "src" / "azoth").mkdir(parents=True)
    (root / "Cargo.toml").write_text("", encoding="utf-8")
    catalog = [
        ("azoth-eos-flash", "eos", "azoth", "A cubic EOS flash. USE WHEN: a flash is wanted."),
        (
            "azoth-hydraulics-pipe-flow",
            "hydraulics",
            "azoth",
            "A pipe pressure drop. USE WHEN: a pressure drop is wanted.",
        ),
        (
            "azoth-psv-orifice-screening",
            "safety",
            "screening",
            "A PSV orifice screen. USE WHEN: a relief orifice is screened.",
        ),
        (
            "azoth-provenance-verification",
            "library",
            "advisory",
            "Verification of a result. USE WHEN: a claim is checked.",
        ),
        (
            "azoth-final-report-writing-style",
            "reporting",
            "advisory",
            "Assemble a report. USE WHEN: a report is drafted.",
        ),
        (
            "azoth-prose-english",
            "reporting",
            "advisory",
            "Write prose. USE WHEN: prose is written.",
        ),
        (
            "azoth-standard-engineering-english",
            "reporting",
            "advisory",
            "Write controlled language. USE WHEN: a procedure is written.",
        ),
        (
            "azoth-data-analysis",
            "reporting",
            "advisory",
            "Review data handling. USE WHEN: a table is built.",
        ),
        (
            "azoth-data-visualisation",
            "reporting",
            "advisory",
            "Review charts. USE WHEN: a chart is built.",
        ),
    ]
    catalog_lines: list[str] = []
    for name, domain, basis, description in catalog:
        catalog_lines += [
            "[[skill]]",
            f'name = "{name}"',
            'version = "0.1.0"',
            f'description = "{description}"',
            f'calculation_basis = "{basis}"',
            f'path = "skills/{domain}/{name}/SKILL.md"',
            f'tags = ["{domain}"]',
        ]
        if basis == "screening":
            catalog_lines.append('tranche = "P11"')
        catalog_lines.append("")
        body = root / "skills" / domain / name / "SKILL.md"
        body.parent.mkdir(parents=True)
        body.write_text(f"# {name}\n", encoding="utf-8")
    (root / "skills.toml").write_text("\n".join(catalog_lines), encoding="utf-8")
    harness = root / "agents" / "deepseek"
    (harness / "skills").mkdir(parents=True)
    (harness / "prompts").mkdir()
    (harness / "plugin").mkdir()
    (harness / "plugin" / "guard.js").write_text("export function apply() {}\n", encoding="utf-8")
    (harness / "plugin" / "delegate.js").write_text(
        "export function apply() {}\n", encoding="utf-8"
    )
    (harness / "workspaces.toml").write_text(
        (ROOT / "agents" / "deepseek" / "workspaces.toml").read_text(encoding="utf-8"),
        encoding="utf-8",
    )
    (harness / "harness.toml").write_text(
        "\n".join(
            [
                "[harness]",
                'tested_dsh = "0.2.2-rc.5"',
                'dsh_version = "0.2.2-rc.5"',
                'tested_node = "22.19"',
                'minimum_web = "0.2.2-rc.2"',
                "max_tasks = 256",
                "",
                "[plugin]",
                "timeout_ms = 120000",
                "max_output_bytes = 4194304",
                "",
                "[plan]",
                "enabled = true",
                'prompt = "prompts/plan.md"',
                "require_plan_after = 1",
                "minimum_candidates = 2",
                "review_after_calcs = 6",
                'hard_warning_codes = ["SOLVER_NOT_CONVERGED", '
                '"TRIVIAL_SOLUTION", "FALLBACK_TO_INPUT"]',
                "resolve_requires_clean_calc = false",
                'external_compute = "ask"',
                'dispensation = "ask"',
                "gate_sanctioned_bridge = true",
                "review_after_minutes = 30",
                "failure_trip_after = 3",
                "job_tools = true",
                "",
                "[plan.risk]",
                "enabled = true",
                "factors = [",
                '  "closed_balances",',
                '  "cross_domain_coupling",',
                '  "unverified_models",',
                '  "contractual_traceability",',
                '  "basis_feasibility",',
                "]",
                'assistant = "planner-assistant"',
                "low_max = 2",
                "medium_max = 3",
                'omitted_band = "high"',
                'pre_delegation_bands = ["low", "medium", "high"]',
                'co_validation_bands = ["high"]',
                'pre_report_bands = ["medium", "high"]',
                'closure_bands = ["high"]',
                "",
                "[plan.warning_categories]",
                'SOLVER_NOT_CONVERGED = "numerical"',
                'TRIVIAL_SOLUTION = "numerical"',
                'FALLBACK_TO_INPUT = "numerical"',
                'OUT_OF_VALID_RANGE = "validity"',
                'RANGE_CHECK_SKIPPED = "validity"',
                'TRANSITIONAL_FLOW = "validity"',
                'MISSING_EVIDENCE = "evidence"',
                "",
                "[hierarchy]",
                "enabled = true",
                'planner = "planner"',
                'reviewer = "reviewer"',
                'assistant = "planner-assistant"',
                'lead_prompt = "prompts/leader.md"',
                'specialist_prompt = "prompts/specialist.md"',
                "max_depth = 2",
                "max_active_subagents = 64",
                "lead_order_start = 100",
                "specialist_order_start = 1000",
                "",
                "[hierarchy.namespaces]",
                'eos = "core"',
                'hydraulics = "core"',
                'process = "core"',
                'pvt = "core"',
                "",
                "[hierarchy.groups.core]",
                'label = "core"',
                'domains = ["library", "eos", "hydraulics"]',
                "",
                "[hierarchy.groups.safety]",
                'label = "safety"',
                'domains = ["safety"]',
                "",
                "[hierarchy.groups.data]",
                'label = "data"',
                'domains = ["reporting"]',
                "",
                "[providers.deepseek]",
                'label = "DeepSeek"',
                'route = "llm-deepseek"',
                'provider = "deepseek-official"',
                'api_key_env = "DEEPSEEK_API_KEY"',
                'default_model = "deepseek-flash"',
                'models = ["deepseek-flash", "deepseek-v4-pro"]',
                "",
                "[providers.openai]",
                'label = "OpenAI"',
                'route = "llm-pi-ai"',
                'provider = "openai"',
                'api_key_env = "OPENAI_API_KEY"',
                'default_model = "gpt-5.5"',
                'models = ["gpt-5.5", "gpt-5.5-pro"]',
                "",
                "[providers.anthropic]",
                'label = "Anthropic"',
                'route = "llm-pi-ai"',
                'provider = "anthropic"',
                'api_key_env = "ANTHROPIC_API_KEY"',
                'default_model = "claude-sonnet-5"',
                'models = ["claude-sonnet-5"]',
                "",
                "[providers.kimi]",
                'label = "Kimi (Moonshot)"',
                'route = "llm-pi-ai"',
                'provider = "moonshotai"',
                'api_key_env = "MOONSHOT_API_KEY"',
                'default_model = "kimi-k2.6"',
                'models = ["kimi-k2.6"]',
                "",
                "[providers.minimax]",
                'label = "MiniMax"',
                'route = "llm-pi-ai"',
                'provider = "minimax"',
                'api_key_env = "MINIMAX_API_KEY"',
                'default_model = "MiniMax-M2.7"',
                'models = ["MiniMax-M2.7"]',
                "",
                "[mcp]",
                "tool_call_timeout_ms = 60000",
                "startup_timeout_ms = 30000",
                "close_timeout_ms = 5000",
                "",
                "[skills]",
                'hazop = ["azoth-eos-flash"]',
                'intake = ["azoth-eos-flash"]',
                "",
                "[studies.hazop]",
                'root = "chair"',
                'roles = ["chair", "process", "safety", "scribe"]',
                'skill = "azoth-hazop"',
                'description = "Run a HAZOP test team."',
                "requires_flowsheet = true",
                "web_only = true",
                "",
                "[studies.intake]",
                'root = "intake-clerk"',
                'roles = ["intake-clerk", "intake-reader", "intake-assessor", "intake-auditor"]',
                'skill = "azoth-intake"',
                'description = "Review supplied claims."',
                "requires_flowsheet = false",
                "web_only = true",
                "root_asks_user = true",
                "",
                "[presets.engineer]",
                'id = "azoth-engineer"',
                "order = 5",
                'name = "Engineer — solo"',
                'description = "One engineer."',
                'prompt = "prompts/engineer.md"',
                "asks_user = true",
                "",
                "[presets.engineer-checker]",
                'id = "azoth-engineer-checker"',
                "order = 6",
                'name = "Engineer — paired (checker + originator)"',
                'description = "A checked engineering study."',
                'prompt = "prompts/engineer-checker.md"',
                'members = ["engineer-originator", "report-editor", "data-scientist", '
                '"data-visualiser"]',
                "asks_user = true",
                "",
                "[presets.engineer-originator]",
                'id = "azoth-engineer-originator"',
                "order = 7",
                'name = "Engineer — originator (paired mode member)"',
                'description = "A pair member."',
                'prompt = "prompts/engineer-originator.md"',
                "",
                "[presets.planner]",
                'id = "azoth-planner"',
                "order = 2",
                'prompt = "prompts/planner.md"',
                "",
                "[presets.planner-assistant]",
                'id = "azoth-planner-assistant"',
                "order = 3",
                'name = "Planner assistant — risk gate"',
                'description = "Enforce basis closure and number traceability before delegation '
                'and before the report."',
                'prompt = "prompts/planner-assistant.md"',
                "",
                "[presets.reviewer]",
                'id = "azoth-reviewer"',
                "order = 90",
                'prompt = "prompts/reviewer.md"',
                "",
                "[deliverables]",
                'experts = ["report-editor", "data-scientist", "data-visualiser"]',
                "",
                "[presets.report-editor]",
                'id = "azoth-report-editor"',
                "order = 91",
                'name = "Report editor"',
                'description = "Review a report."',
                'prompt = "prompts/report-editor.md"',
                'skills = ["azoth-final-report-writing-style", "azoth-prose-english", '
                '"azoth-standard-engineering-english"]',
                "",
                "[presets.data-scientist]",
                'id = "azoth-data-scientist"',
                "order = 92",
                'name = "Data scientist"',
                'description = "Review data handling."',
                'prompt = "prompts/data-scientist.md"',
                'skills = ["azoth-data-analysis"]',
                "",
                "[presets.data-visualiser]",
                'id = "azoth-data-visualiser"',
                "order = 93",
                'name = "Data visualiser"',
                'description = "Review charts."',
                'prompt = "prompts/data-visualiser.md"',
                'skills = ["azoth-data-visualisation"]',
                "",
                "[presets.chair]",
                'id = "azoth-hazop-chair"',
                "order = 10",
                'prompt = "prompts/chair.md"',
                "",
                "[presets.process]",
                'id = "azoth-process"',
                "order = 11",
                'prompt = "prompts/process.md"',
                "",
                "[presets.safety]",
                'id = "azoth-safety"',
                "order = 12",
                'prompt = "prompts/safety.md"',
                "",
                "[presets.scribe]",
                'id = "azoth-scribe"',
                "order = 13",
                'prompt = "prompts/scribe.md"',
                "",
                "[presets.intake-clerk]",
                'id = "azoth-intake-clerk"',
                "order = 20",
                'prompt = "prompts/intake-clerk.md"',
                "",
                "[presets.intake-reader]",
                'id = "azoth-intake-reader"',
                "order = 21",
                'prompt = "prompts/intake-reader.md"',
                "",
                "[presets.intake-assessor]",
                'id = "azoth-intake-assessor"',
                "order = 22",
                'prompt = "prompts/intake-assessor.md"',
                "",
                "[presets.intake-auditor]",
                'id = "azoth-intake-auditor"',
                "order = 23",
                'prompt = "prompts/intake-auditor.md"',
                "",
            ]
        ),
        encoding="utf-8",
    )
    for skill in ("azoth-hazop", "azoth-intake"):
        (harness / "skills" / f"{skill}.md").write_bytes(
            (ROOT / "agents" / "deepseek" / "skills" / f"{skill}.md").read_bytes()
        )
    for name in (
        "engineer",
        "planner",
        "reviewer",
        "leader",
        "specialist",
        "engineer-checker",
        "engineer-originator",
        "report-editor",
        "data-scientist",
        "data-visualiser",
        "chair",
        "process",
        "safety",
        "scribe",
        "intake-clerk",
        "intake-reader",
        "intake-assessor",
        "intake-auditor",
        "plan",
        "planner-assistant",
    ):
        (harness / "prompts" / f"{name}.md").write_bytes(
            (ROOT / "agents" / "deepseek" / "prompts" / f"{name}.md").read_bytes()
        )
    ui = harness / "ui"
    ui.mkdir()
    (ui / "index.js").write_text("export function apply() {}\n", encoding="utf-8")
    (ui / "client.js").write_text(
        "const MODE_COPY = {\n"
        "  'azoth-planner': {},\n"
        "  'azoth-engineer': {},\n"
        "  'azoth-engineer-checker': {},\n"
        "  'azoth-hazop-chair': {},\n"
        "  'azoth-intake-clerk': {},\n"
        "}\n"
        "window.__ModuleLoader__.load({ id: 'azoth-dsh-ui', factory() { return {} } })\n",
        encoding="utf-8",
    )
    (ui / "package.json").write_text(
        json.dumps(
            {
                "name": "azoth-dsh-ui",
                "exports": {".": "./index.js", "./client": "./client.js"},
                "dsh": {"client": {"platform": "web"}},
            }
        ),
        encoding="utf-8",
    )
    demo = root / "specs" / "flowsheets" / "demo.toml"
    demo.parent.mkdir(parents=True)
    demo.write_text("", encoding="utf-8")
    return root


def _args(root: Path, *extra: str) -> tuple[Any, dict[str, Any]]:
    args = launch_dsh.parser().parse_args([*extra])
    args.root = str(root)
    config = tomllib.loads((root / "agents" / "deepseek" / "harness.toml").read_text())
    if args.provider is not None and args.model is None:
        args.model = str(config["providers"][args.provider]["default_model"])
    return args, config


def _toolchain(root: Path) -> launch_dsh.Toolchain:
    return launch_dsh.Toolchain(
        python=Path(sys.executable),
        dsh=launch_dsh.Command(("dsh",)),
        azoth=launch_dsh.Command(("azoth",)),
        node=None,
        root=root,
        dsh_home=root / ".dsh-home",
    )


def _rows(root: Path, *extra: str) -> list[dict[str, Any]]:
    args, config = _args(root, *extra)
    return cast("list[dict[str, Any]]", launch_dsh.build_overlay(args, _toolchain(root), config))


def _find(rows: list[dict[str, Any]], row_id: str) -> dict[str, Any] | None:
    for row in rows:
        if row.get("id") == row_id:
            return row
        for inserted in row.get("insert", []):
            if inserted.get("id") == row_id:
                return cast("dict[str, Any]", inserted)
    return None


def _plugins(preset: dict[str, Any]) -> dict[str, Any]:
    return {plugin["id"]: plugin for plugin in preset["config"]["plugins"]}


@pytest.fixture(autouse=True)
def _no_provider_keys(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in (
        "DEEPSEEK_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "MOONSHOT_API_KEY",
        "MINIMAX_API_KEY",
    ):
        monkeypatch.delenv(name, raising=False)


def _store_credentials(home: Path, *refs: str) -> None:
    home.mkdir(parents=True, exist_ok=True)
    (home / ".credentials.yaml").write_text(
        "version: 1\nrecords: {}\nrefs:\n" + "".join(f"  {ref}: {{}}\n" for ref in refs),
        encoding="utf-8",
    )


def test_a_namespace_mapped_to_an_unknown_group_is_refused(tmp_path: Path) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace('pvt = "core"', 'pvt = "nonsense"'),
        encoding="utf-8",
    )
    args, config = _args(root, "--web", "--permission-mode", "read-only")

    with pytest.raises(SystemExit, match="unknown group"):
        launch_dsh._hierarchy_plan(args, config)


def test_default_web_overlay_mounts_the_planner_hierarchy(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--flowsheet", "case.toml")
    assert _find(rows, "mcp-azoth-flowsheet") is not None
    assert _find(rows, "azoth-ui") is not None
    assert _find(rows, "azoth-plan") is not None
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-planner"
    team = _find(rows, "agent-team")
    assert team is not None
    assert team["config"]["defaultEnabled"] is True
    host = _find(rows, "subagent")
    assert host is not None
    assert host["config"] == {"maxDepth": 2, "maxActiveSubagents": 64}
    for row_id in (
        "skill-filesystem",
        "tool-skill",
        "tool-subagent",
        "tool-subagent-control",
        "tool-subagent-fork",
    ):
        row = _find(rows, row_id)
        assert row is not None and row["disabled"] is True
    planner = _find(rows, "preset-azoth-planner")
    assert planner is not None
    plugins = _plugins(planner)
    subagent = plugins["tool-subagent"]["config"]
    assert subagent["agentPreset"] == "azoth-lead-core"
    assert subagent["allowedAgentPresets"] == [
        "azoth-lead-core",
        "azoth-lead-safety",
        "azoth-lead-data",
        "azoth-reviewer",
        "azoth-planner-assistant",
        "azoth-report-editor",
        "azoth-data-scientist",
        "azoth-data-visualiser",
    ]
    assert subagent["maxDepth"] == 2
    assert "tool-ask-user" in plugins
    for preset in (
        "azoth-lead-core",
        "azoth-lead-safety",
        "azoth-eos-flash",
        "azoth-psv-orifice-screening",
        "azoth-reviewer",
        "azoth-planner-assistant",
        "azoth-report-editor",
        "azoth-data-scientist",
        "azoth-data-visualiser",
        "azoth-engineer",
        "azoth-engineer-checker",
        "azoth-engineer-originator",
    ):
        assert _find(rows, f"preset-{preset}") is not None

    solo = _find(rows, "preset-azoth-engineer")
    assert solo is not None
    assert solo["config"]["name"] == "Engineer — solo"
    solo_plugins = {plugin["id"]: plugin for plugin in solo["config"]["plugins"]}
    assert solo_plugins["tool-fs-search"]["config"]["sampleOverCapGlobResults"] is False
    assert solo_plugins["tool-todo"]["config"]["allowParallelInProgress"] is True
    assert "tool-jobs" in solo_plugins
    assert "tool-ask-user" in solo_plugins

    checker = _find(rows, "preset-azoth-engineer-checker")
    assert checker is not None
    assert checker["config"]["name"] == "Engineer — paired (checker + originator)"
    checker_plugins = {plugin["id"]: plugin for plugin in checker["config"]["plugins"]}
    assert checker_plugins["tool-subagent-control"]["config"]["interrupt"] is False
    assert checker_plugins["tool-subagent"]["config"]["allowedAgentPresets"] == [
        "azoth-engineer-originator",
        "azoth-report-editor",
        "azoth-data-scientist",
        "azoth-data-visualiser",
    ]
    assert checker_plugins["tool-subagent"]["config"]["maxDepth"] == 1
    assert "tool-ask-user" in checker_plugins
    assert "tool-jobs" in checker_plugins
    assert "time-context" in checker_plugins
    assert "compaction" in checker_plugins

    originator = _find(rows, "preset-azoth-engineer-originator")
    assert originator is not None
    originator_plugins = {plugin["id"]: plugin for plugin in originator["config"]["plugins"]}
    assert "tool-subagent" not in originator_plugins
    assert "tool-subagent-control" not in originator_plugins
    assert "tool-ask-user" not in originator_plugins
    assert "tool-jobs" in originator_plugins
    assert "time-context" in originator_plugins
    assert "compaction" in originator_plugins
    for study_preset in (
        "azoth-hazop-chair",
        "azoth-process",
        "azoth-safety",
        "azoth-scribe",
        "azoth-intake-clerk",
        "azoth-intake-reader",
        "azoth-intake-assessor",
        "azoth-intake-auditor",
    ):
        assert _find(rows, f"preset-{study_preset}") is not None


def test_headless_hierarchy_mounts_presets_and_disables_the_host_plane(
    tmp_path: Path,
) -> None:
    rows = _rows(_root(tmp_path), "--headless", "--flowsheet", "case.toml")
    persona = _find(rows, "system-prompt")
    assert persona is not None
    assert "chemical-engineering calculation library" in persona["config"]["personaPrefix"]
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-planner"
    root = _find(rows, "azoth-preset-root")
    assert root is not None
    assert root["config"]["preset"] == "azoth-planner"
    assert _find(rows, "preset-azoth-planner") is not None
    assert _find(rows, "preset-azoth-eos-flash") is not None
    assert _find(rows, "preset-azoth-report-editor") is not None
    assert _find(rows, "preset-azoth-data-scientist") is not None
    assert _find(rows, "preset-azoth-data-visualiser") is not None
    assert _find(rows, "preset-azoth-engineer") is None
    for row_id in (
        "skill-filesystem",
        "tool-skill",
        "tool-subagent",
        "tool-subagent-control",
        "tool-subagent-fork",
    ):
        row = _find(rows, row_id)
        assert row is not None and row["disabled"] is True
    for row in rows:
        for inserted in row.get("insert", []):
            preset_id = str(inserted.get("id", ""))
            if not preset_id.startswith("preset-"):
                continue
            ids = {plugin["id"] for plugin in inserted["config"]["plugins"]}
            assert "tool-ask-user" not in ids
    assert _find(rows, "preset-azoth-engineer-checker") is None
    assert _find(rows, "preset-azoth-engineer-originator") is None
    plan = _find(rows, "azoth-plan")
    assert plan is not None
    assert plan["config"]["externalCompute"] == "deny"
    assert plan["config"]["dispensation"] == "deny"


def test_lead_presets_scope_their_group_skills(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--flowsheet", "case.toml")
    lead = _find(rows, "preset-azoth-lead-core")
    assert lead is not None
    plugins = _plugins(lead)
    filesystem = plugins["skill-filesystem"]["config"]
    assert filesystem["includeDefaultRoots"] is False
    assert filesystem["customSkillDirs"] == [
        str(root / ".dsh" / "agent-skills" / "azoth-lead-core")
    ]
    subagent = plugins["tool-subagent"]["config"]
    assert subagent["agentPreset"] == "azoth-eos-flash"
    assert subagent["allowedAgentPresets"] == [
        "azoth-eos-flash",
        "azoth-hydraulics-pipe-flow",
        "azoth-provenance-verification",
    ]
    assert subagent["maxDepth"] == 2


def test_specialist_presets_scope_one_skill_and_cannot_delegate(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--flowsheet", "case.toml")
    specialist = _find(rows, "preset-azoth-psv-orifice-screening")
    assert specialist is not None
    plugins = _plugins(specialist)
    assert "tool-subagent" not in plugins
    assert "tool-subagent-control" not in plugins
    filesystem = plugins["skill-filesystem"]["config"]
    assert filesystem["customSkillDirs"] == [
        str(root / ".dsh" / "agent-skills" / "azoth-psv-orifice-screening")
    ]
    prefix = plugins["persona"]["config"]["prefix"]
    assert "azoth-psv-orifice-screening" in prefix
    assert "screening" in prefix


def test_reviewer_preset_is_scoped_and_leaf(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--flowsheet", "case.toml")
    reviewer = _find(rows, "preset-azoth-reviewer")
    assert reviewer is not None
    plugins = _plugins(reviewer)
    assert "tool-subagent" not in plugins
    assert "tool-subagent-control" not in plugins
    assert plugins["skill-filesystem"]["config"]["customSkillDirs"] == [
        str(root / ".dsh" / "agent-skills" / "azoth-reviewer")
    ]
    assert "azoth-provenance-verification" in plugins["persona"]["config"]["prefix"]


EXPERT_SKILLS = {
    "azoth-report-editor": (
        "azoth-final-report-writing-style",
        "azoth-prose-english",
        "azoth-standard-engineering-english",
    ),
    "azoth-data-scientist": ("azoth-data-analysis",),
    "azoth-data-visualiser": ("azoth-data-visualisation",),
}


def test_expert_presets_are_scoped_leaves(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--flowsheet", "case.toml")
    for preset_id, names in EXPERT_SKILLS.items():
        preset = _find(rows, f"preset-{preset_id}")
        assert preset is not None
        plugins = _plugins(preset)
        assert "tool-subagent" not in plugins
        assert "tool-subagent-control" not in plugins
        assert plugins["skill-filesystem"]["config"]["customSkillDirs"] == [
            str(root / ".dsh" / "agent-skills" / preset_id)
        ]
        prefix = plugins["persona"]["config"]["prefix"]
        for name in names:
            assert name in prefix


def test_no_team_web_mounts_the_deliverable_experts(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--no-team", "--flowsheet", "case.toml")
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-engineer"
    for preset_id in EXPERT_SKILLS:
        assert _find(rows, f"preset-{preset_id}") is not None
    assert _find(rows, "preset-azoth-planner") is not None


def test_headless_no_team_mounts_no_experts(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--headless", "--no-team", "--flowsheet", "case.toml")
    for preset_id in EXPERT_SKILLS:
        assert _find(rows, f"preset-{preset_id}") is None
    args, config = _args(root, "--headless", "--no-team")
    assert launch_dsh.export_agent_skills_for_launch(args, config) == 0


def test_software_persona_mounts_no_experts(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--persona", "software")
    for preset_id in EXPERT_SKILLS:
        assert _find(rows, f"preset-{preset_id}") is None
    args, config = _args(root, "--persona", "software")
    assert launch_dsh.export_agent_skills_for_launch(args, config) == 0


def test_a_study_keeps_the_full_roster_and_experts(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--study", "hazop", "--flowsheet", "case.toml")
    for preset_id in EXPERT_SKILLS:
        assert _find(rows, f"preset-{preset_id}") is not None
    assert _find(rows, "preset-azoth-planner") is not None
    args, config = _args(root, "--study", "hazop")
    assert launch_dsh.export_agent_skills_for_launch(args, config) > 0


def test_every_mounted_preset_id_is_unique(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--flowsheet", "case.toml")
    ids = [
        str(inserted["config"]["id"])
        for row in rows
        for inserted in row.get("insert", [])
        if inserted.get("name") == "@deepseek-ai/dsh-agent-preset"
    ]
    assert len(ids) == len(set(ids))


def test_hierarchy_skill_scopes_are_written_with_manifests(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--skills", "full")
    assert launch_dsh.export_agent_skills_for_launch(args, config) > 0
    base = root / ".dsh" / "agent-skills"
    lead = base / "azoth-lead-core"
    assert (lead / "azoth-eos-flash.md").is_file()
    assert (lead / ".manifest.json").is_file()
    specialist = base / "azoth-eos-flash"
    assert (specialist / "azoth-eos-flash.md").is_file()
    assert not (specialist / "azoth-hydraulics-pipe-flow.md").exists()
    manifest = json.loads((base / ".manifest.json").read_text())
    assert "azoth-eos-flash" in manifest["dirs"]
    assert manifest["dirs"]["azoth-report-editor"] == 3
    assert manifest["dirs"]["azoth-data-scientist"] == 1
    assert manifest["dirs"]["azoth-data-visualiser"] == 1
    assert (base / "azoth-report-editor" / "azoth-prose-english.md").is_file()
    assert not (base / "azoth-report-editor" / "azoth-data-analysis.md").exists()
    stale = base / "stale" / "x.md"
    stale.parent.mkdir(parents=True)
    stale.write_text("x", encoding="utf-8")
    manifest["dirs"]["stale"] = 1
    (base / ".manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    launch_dsh.export_agent_skills_for_launch(args, config)
    assert not (base / "stale").exists()


def test_no_team_exports_the_full_scope_tree(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--no-team")
    assert launch_dsh.export_agent_skills_for_launch(args, config) > 5
    base = root / ".dsh" / "agent-skills"
    manifest = json.loads((base / ".manifest.json").read_text())
    assert set(EXPERT_SKILLS) <= set(manifest["dirs"])
    assert "azoth-lead-core" in manifest["dirs"]
    assert (base / "azoth-data-scientist" / "azoth-data-analysis.md").is_file()
    status, detail = launch_dsh.agent_skills_report(args, config)
    assert status == "ok"
    assert "scoped skill trees current" in detail


def test_no_team_keeps_the_hierarchy_scopes(tmp_path: Path) -> None:
    root = _root(tmp_path)
    hierarchy_args, config = _args(root, "--skills", "full")
    launch_dsh.export_agent_skills_for_launch(hierarchy_args, config)
    base = root / ".dsh" / "agent-skills"
    assert (base / "azoth-lead-core").is_dir()
    no_team_args, no_team_config = _args(root, "--no-team")
    assert launch_dsh.export_agent_skills_for_launch(no_team_args, no_team_config) > 5
    assert (base / "azoth-lead-core").is_dir()


def test_probe_preset_reports_the_deliverable_experts(tmp_path: Path) -> None:
    root = _root(tmp_path)
    toolchain = _toolchain(root)
    args, config = _args(root)
    check = launch_dsh._probe_preset(args, toolchain, config)
    assert check is not None and check.status == "ok"
    assert "3 deliverable experts" in check.detail
    no_team_args, no_team_config = _args(root, "--no-team")
    check = launch_dsh._probe_preset(no_team_args, toolchain, no_team_config)
    assert check is not None and check.status == "ok"
    assert "3 deliverable experts" in check.detail


@pytest.mark.parametrize(
    ("old", "new", "match"),
    [
        (
            'experts = ["report-editor", "data-scientist", "data-visualiser"]',
            'experts = ["report-editor", "report-editor"]',
            "twice",
        ),
        (
            'experts = ["report-editor", "data-scientist", "data-visualiser"]',
            "experts = []",
            "at least one",
        ),
        ('skills = ["azoth-data-analysis"]', 'skills = ["azoth-nope"]', "unknown skill"),
        (
            'id = "azoth-data-scientist"',
            'id = "azoth-data-analysis"',
            "catalog skill",
        ),
        ('id = "azoth-data-scientist"', 'id = "azoth-engineer"', "collides"),
        ("order = 92", "order = 91", "order"),
        (
            'members = ["engineer-originator", "report-editor", "data-scientist", '
            '"data-visualiser"]',
            'members = ["engineer-originator"]',
            "every deliverable expert",
        ),
    ],
)
def test_deliverable_expert_config_is_validated(
    tmp_path: Path, old: str, new: str, match: str
) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    text = path.read_text(encoding="utf-8")
    assert old in text
    path.write_text(text.replace(old, new, 1), encoding="utf-8")
    with pytest.raises(SystemExit, match=match):
        _rows(root)


@pytest.mark.parametrize(
    ("old", "new", "match"),
    [
        ('domains = ["safety"]', 'domains = ["safety", "nope"]', "unknown domain"),
        ('domains = ["safety"]', 'domains = ["eos"]', "more than once"),
    ],
)
def test_hierarchy_group_coverage_is_validated(
    tmp_path: Path, old: str, new: str, match: str
) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    path.write_text(path.read_text(encoding="utf-8").replace(old, new), encoding="utf-8")
    with pytest.raises(SystemExit, match=match):
        _rows(root)


def test_an_unassigned_domain_fails(tmp_path: Path) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    text = path.read_text(encoding="utf-8")
    start = text.index("[hierarchy.groups.safety]")
    end = text.index("[providers.deepseek]")
    path.write_text(text[:start] + text[end:], encoding="utf-8")
    with pytest.raises(SystemExit, match="unassigned"):
        _rows(root)


def test_max_agents_overrides_the_host_pool(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--max-agents", "32", "--flowsheet", "case.toml")
    host = _find(rows, "subagent")
    assert host is not None
    assert host["config"]["maxActiveSubagents"] == 32


def test_hierarchy_requires_the_full_catalog(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="needs --skills full"):
        launch_dsh.main(["--print-config", "--skills", "hazop", "--root", str(root)])


def test_no_team_selects_the_engineer_default(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--no-team", "--flowsheet", "case.toml")
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-engineer"
    # The roster is one roster: --no-team chooses the default, it does not drop the modes.
    assert _find(rows, "agent-team") is not None
    assert _find(rows, "subagent") is not None
    assert _find(rows, "preset-azoth-planner") is not None
    assert _find(rows, "preset-azoth-hazop-chair") is not None


def test_prompt_templates_leave_no_placeholder(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--flowsheet", "case.toml")
    for row in rows:
        for inserted in row.get("insert", []):
            if not str(inserted.get("id", "")).startswith("preset-"):
                continue
            for plugin in inserted["config"]["plugins"]:
                if plugin["id"] == "persona":
                    assert "{{" not in plugin["config"]["prefix"]


def test_allow_external_compute_is_the_launch_permission(tmp_path: Path) -> None:
    rows = _rows(
        _root(tmp_path), "--headless", "--allow-external-compute", "--flowsheet", "case.toml"
    )
    plan = _find(rows, "azoth-plan")
    assert plan is not None
    assert plan["config"]["externalCompute"] == "allow"


def test_overlay_mounts_the_planning_guard_once(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--flowsheet", "case.toml")
    row = _find(rows, "azoth-plan")
    assert row is not None
    assert row["name"].endswith("plugin/guard.js")
    config = row["config"]
    assert config["requirePlanAfter"] == 1
    assert config["minimumCandidates"] == 2
    assert config["reviewAfterCalcs"] == 6
    assert "SOLVER_NOT_CONVERGED" in config["hardWarningCodes"]
    assert config["warningCategories"]["OUT_OF_VALID_RANGE"] == "validity"
    assert config["externalCompute"] == "ask"
    assert config["dispensation"] == "ask"
    assert config["gateSanctionedBridge"] is True
    assert config["reviewAfterMinutes"] == 30
    assert config["failureTripAfter"] == 3
    assert "planning guard" in config["policy"].lower()
    mounted = [
        inserted
        for row in rows
        for inserted in row.get("insert", [])
        if inserted.get("id") == "azoth-plan"
    ]
    assert len(mounted) == 1


def test_planning_guard_can_be_disabled(tmp_path: Path) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace("enabled = true", "enabled = false", 1),
        encoding="utf-8",
    )
    assert _find(_rows(root), "azoth-plan") is None


def test_an_unknown_dispensation_mode_is_refused(tmp_path: Path) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace(
            'dispensation = "ask"', 'dispensation = "maybe"', 1
        ),
        encoding="utf-8",
    )
    with pytest.raises(SystemExit, match="dispensation"):
        _rows(root, "--flowsheet", "case.toml")


def test_job_tools_can_be_disabled(tmp_path: Path) -> None:
    root = _root(tmp_path)
    path = root / "agents" / "deepseek" / "harness.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace("job_tools = true", "job_tools = false"),
        encoding="utf-8",
    )
    rows = _rows(root, "--flowsheet", "case.toml")
    preset = _find(rows, "preset-azoth-engineer")
    assert preset is not None
    plugins = {plugin["id"]: plugin for plugin in preset["config"]["plugins"]}
    assert "tool-jobs" not in plugins


def test_a_study_keeps_the_guard_and_ui(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--study", "hazop", "--flowsheet", "case.toml")
    assert _find(rows, "azoth-plan") is not None
    assert _find(rows, "azoth-ui") is not None
    team = [row for row in rows if row.get("id") == "agent-team"]
    assert len(team) == 1


@pytest.mark.parametrize(
    ("choice", "provider", "model", "key_env"),
    [
        ("openai", "openai", "gpt-5.5", "OPENAI_API_KEY"),
        ("anthropic", "anthropic", "claude-sonnet-5", "ANTHROPIC_API_KEY"),
        ("kimi", "moonshotai", "kimi-k2.6", "MOONSHOT_API_KEY"),
        ("minimax", "minimax", "MiniMax-M2.7", "MINIMAX_API_KEY"),
    ],
)
def test_a_headless_provider_choice_sets_the_default_and_mounts_only_its_route(
    tmp_path: Path, choice: str, provider: str, model: str, key_env: str
) -> None:
    rows = _rows(
        _root(tmp_path),
        "--headless",
        "--provider",
        choice,
        "--flowsheet",
        "case.toml",
    )
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {"provider": provider, "model": model}
    routes = _find(rows, "llm-pi-ai")
    assert routes is not None
    assert set(routes["config"]["providers"]) == {provider}
    assert routes["config"]["providers"][provider]["apiKeyEnv"] == key_env
    deepseek = _find(rows, "llm-deepseek")
    assert deepseek is not None
    assert deepseek["disabled"] is True
    account = _find(rows, "llm-deepseek-account")
    assert account is not None
    assert account["disabled"] is True


def test_headless_deepseek_mounts_the_native_route_only(tmp_path: Path) -> None:
    rows = _rows(
        _root(tmp_path),
        "--headless",
        "--provider",
        "deepseek",
        "--flowsheet",
        "case.toml",
    )
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {"provider": "deepseek-official", "model": "deepseek-flash"}
    assert _find(rows, "llm-pi-ai") is None
    deepseek = _find(rows, "llm-deepseek")
    assert deepseek is not None
    assert deepseek["config"]["models"] == [
        {"id": "deepseek-flash"},
        {"id": "deepseek-v4-pro"},
    ]
    account = _find(rows, "llm-deepseek-account")
    assert account is not None
    assert account["disabled"] is True


def test_a_web_overlay_leaves_provider_settings_native(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path))
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {"provider": "", "model": ""}
    assert _find(rows, "llm-pi-ai") is None
    assert _find(rows, "llm-deepseek") is None
    account = _find(rows, "llm-deepseek-account")
    assert account is not None
    assert account["disabled"] is True
    assert _find(rows, "azoth-ui") is not None
    # The azoth provider picker owns first-run onboarding on web.
    models = _find(rows, "ui-settings-models")
    assert models is not None
    assert models["config"] == {"credentialOnboarding": False}
    general = _find(rows, "ui-settings-general")
    assert general is not None
    assert general["config"] == {"welcomeNoticeVersion": "2026-09-28.1"}


def test_a_web_launch_ignores_the_provider_choice_for_the_default(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--provider", "openai", "--model", "gpt-5.5")
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {"provider": "", "model": ""}
    assert _find(rows, "llm-pi-ai") is None


def test_an_ambient_key_never_becomes_a_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("OPENAI_API_KEY", "x")
    rows = _rows(_root(tmp_path))
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {
        "provider": "",
        "model": "",
    }


def test_a_stored_key_is_available(tmp_path: Path) -> None:
    root = _root(tmp_path)
    _, config = _args(root)
    home = tmp_path / "home"
    _store_credentials(home, "DEEPSEEK_API_KEY")
    assert launch_dsh.available_providers(config, home) == ["deepseek"]


def test_stored_and_exported_keys_keep_harness_order(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    _, config = _args(root)
    home = tmp_path / "home"
    _store_credentials(home, "DEEPSEEK_API_KEY")
    monkeypatch.setenv("OPENAI_API_KEY", "x")
    assert launch_dsh.available_providers(config, home) == ["deepseek", "openai"]


def test_a_missing_key_names_the_env_and_settings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    args, config = _args(_root(tmp_path), "--provider", "deepseek")
    monkeypatch.delenv("DEEPSEEK_API_KEY", raising=False)
    warning = launch_dsh.key_warning(args, config)
    assert warning is not None
    assert "DEEPSEEK_API_KEY" in warning
    assert "Settings -> Models" in warning
    monkeypatch.setenv("DEEPSEEK_API_KEY", "x")
    assert launch_dsh.key_warning(args, config) is None


def test_no_provider_key_points_at_the_startup_setup(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    args, config = _args(_root(tmp_path))
    for name in (
        "DEEPSEEK_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "MOONSHOT_API_KEY",
        "MINIMAX_API_KEY",
    ):
        monkeypatch.delenv(name, raising=False)
    warning = launch_dsh.key_warning(args, config)
    assert warning is not None
    assert "will ask" in warning


def test_export_writes_the_user_root_too(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--skills", "hazop")
    args.root = str(root)
    home = tmp_path / "home"
    written = launch_dsh.export_skills_for_launch(args, config, home)
    assert written >= 1
    assert (home / "skills" / "azoth-eos-flash.md").is_file()
    assert (root / ".dsh" / "skills" / "azoth-eos-flash.md").is_file()


def test_software_persona_leaves_the_shipped_standard_root(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--persona", "software", "--flowsheet", "case.toml")
    assert _find(rows, "azoth-ui") is None
    assert _find(rows, "agent-preset-registry") is None
    assert _find(rows, "preset-azoth-engineer") is None
    assert _find(rows, "preset-azoth-engineer-checker") is None
    assert _find(rows, "preset-azoth-engineer-originator") is None
    assert _find(rows, "llm-deepseek") is None


def test_study_overlay_wires_the_team_and_four_presets(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--study", "hazop", "--flowsheet", "case.toml")
    team = _find(rows, "agent-team")
    assert team is not None
    assert team["config"]["defaultEnabled"] is True
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-hazop-chair"
    assert _find(rows, "azoth-ui") is not None
    assert _find(rows, "preset-azoth-planner") is not None
    assert _find(rows, "preset-azoth-engineer") is not None
    assert _find(rows, "preset-azoth-engineer-checker") is not None
    assert _find(rows, "preset-azoth-engineer-originator") is not None
    chair = _find(rows, "preset-azoth-hazop-chair")
    assert chair is not None
    subagent = next(
        plugin for plugin in chair["config"]["plugins"] if plugin["id"] == "tool-subagent"
    )
    assert subagent["config"]["allowedAgentPresets"] == [
        "azoth-process",
        "azoth-safety",
        "azoth-scribe",
    ]
    for preset in ("azoth-process", "azoth-safety", "azoth-scribe"):
        assert _find(rows, f"preset-{preset}") is not None


def test_intake_study_overlay_wires_the_clerk_and_three_roles(tmp_path: Path) -> None:
    rows = _rows(_root(tmp_path), "--study", "intake")
    team = _find(rows, "agent-team")
    assert team is not None
    assert team["config"]["defaultEnabled"] is True
    registry = _find(rows, "agent-preset-registry")
    assert registry is not None
    assert registry["config"]["default"] == "azoth-intake-clerk"
    assert _find(rows, "azoth-ui") is not None
    assert _find(rows, "preset-azoth-planner") is not None
    assert _find(rows, "preset-azoth-engineer") is not None
    clerk = _find(rows, "preset-azoth-intake-clerk")
    assert clerk is not None
    plugins = {plugin["id"]: plugin for plugin in clerk["config"]["plugins"]}
    assert plugins["tool-subagent"]["config"]["allowedAgentPresets"] == [
        "azoth-intake-reader",
        "azoth-intake-assessor",
        "azoth-intake-auditor",
    ]
    assert "tool-ask-user" in plugins
    for preset in (
        "azoth-intake-clerk",
        "azoth-intake-reader",
        "azoth-intake-assessor",
        "azoth-intake-auditor",
    ):
        assert _find(rows, f"preset-{preset}") is not None


def test_headless_study_is_refused(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="web profile"):
        launch_dsh.main(
            ["--headless", "--study", "hazop", "--flowsheet", "case.toml", "--root", str(root)]
        )


def test_headless_requires_a_provider(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="--provider is required"):
        launch_dsh.main(
            ["headless", "--permission-mode", "read-only", "--root", str(root), "size a pump"]
        )


def test_headless_requires_the_selected_providers_key(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="OPENAI_API_KEY"):
        launch_dsh.main(
            [
                "headless",
                "--permission-mode",
                "read-only",
                "--provider",
                "openai",
                "--root",
                str(root),
                "size a pump",
            ]
        )


def test_model_needs_a_provider(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="--provider"):
        launch_dsh.main(["--print-config", "--model", "gpt-5.5", "--root", str(root)])


def test_a_gateway_replaces_the_hosted_provider(tmp_path: Path) -> None:
    rows = _rows(
        _root(tmp_path),
        "--base-url",
        "http://127.0.0.1:8000/v1",
        "--model",
        "local-model",
    )
    gateway = _find(rows, "llm-pi-ai")
    assert gateway is not None
    route = gateway["config"]["providers"]["azoth-gateway"]
    assert route["baseURL"] == "http://127.0.0.1:8000/v1"
    assert route["models"] == [{"id": "local-model"}]
    default = _find(rows, "agent-default-model")
    assert default is not None
    assert default["config"] == {"provider": "azoth-gateway", "model": "local-model"}
    deepseek = _find(rows, "llm-deepseek")
    assert deepseek is not None
    assert deepseek["disabled"] is True
    account = _find(rows, "llm-deepseek-account")
    assert account is not None
    assert account["disabled"] is True


def test_render_yaml_quotes_names_and_keeps_prompts_as_blocks(tmp_path: Path) -> None:
    text = launch_dsh.render_yaml(_rows(_root(tmp_path), "--study", "hazop"))
    assert "- insert:" in text
    assert 'name: "@deepseek-ai/dsh-agent-preset"' in text
    assert "prefix: |" in text
    assert "allowedAgentPresets:" in text


def test_skill_export_writes_a_manifest_and_removes_a_stale_entry(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--skills", "hazop")
    assert launch_dsh.export_skills_for_launch(args, config) == 3
    skills = root / ".dsh" / "skills"
    assert (skills / "azoth-eos-flash.md").is_file()
    assert (skills / "azoth-hazop.md").is_file()
    assert (skills / "azoth-intake.md").is_file()
    manifest = json.loads((skills / ".manifest.json").read_text())
    assert set(manifest["skills"]) == {
        "azoth-eos-flash",
        "azoth-hazop",
        "azoth-intake",
    }

    stale = skills / "old-skill.md"
    stale.write_text("# old\n", encoding="utf-8")
    manifest["skills"]["old-skill"] = "x"
    (skills / ".manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    launch_dsh.export_skills_for_launch(args, config)
    assert not stale.exists()


def test_skills_report_warns_before_the_first_export(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--skills", "hazop")
    status, detail = launch_dsh.skills_report(args, config)
    assert status == "warn"
    assert "not exported" in detail
    (root / ".dsh" / "skills").mkdir(parents=True)
    status, detail = launch_dsh.skills_report(args, config)
    assert status == "fail"
    assert "missing" in detail


def test_check_is_read_only_and_reports_the_fake_runtime(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _root(tmp_path)
    args, config = _args(root, "--skills", "full")
    launch_dsh.export_skills_for_launch(args, config)

    fake = tmp_path / "dsh"
    fake.write_text('#!/bin/sh\nif [ "$1" = "--version" ]; then echo 0.2.2; exit 0; fi\nexit 0\n')
    fake.chmod(0o755)

    before = {path.relative_to(root) for path in root.rglob("*")}
    code = launch_dsh.main(
        ["--check", "--json", "--root", str(root), "--dsh", str(fake), "--skills", "full"]
    )
    after = {path.relative_to(root) for path in root.rglob("*")}
    assert before == after, "the check wrote into the tree"
    report = json.loads(capsys.readouterr().out)
    assert report["schema"] == "azoth.launch-check/1"
    assert report["checks"]
    assert all("status" in check for check in report["checks"])
    assert {"workspace", "preset", "ui", "contract"} <= {
        check["name"] for check in report["checks"]
    }
    assert code in (0, 1)


def test_print_config_does_not_write(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    root = _root(tmp_path)
    code = launch_dsh.main(["--print-config", "--root", str(root)])
    assert code == 0
    output = capsys.readouterr().out
    assert "- id:" in output
    assert "preset-azoth-engineer" in output
    assert "preset-azoth-planner" in output
    assert "azoth-ui" in output
    assert "mcp-azoth-flowsheet" in output
    assert "preset-azoth-hazop-chair" in output
    assert "ui-settings-models" in output
    assert "azoth-none" not in output
    assert not (root / ".dsh" / "patches").exists()


def test_print_config_can_leave_out_the_demo_and_the_engineer_ui(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _root(tmp_path)
    code = launch_dsh.main(
        ["--print-config", "--no-flowsheet", "--persona", "software", "--root", str(root)]
    )
    assert code == 0
    output = capsys.readouterr().out
    assert "mcp-azoth-flowsheet" not in output
    assert "preset-azoth-engineer" not in output
    assert "azoth-ui" not in output


def test_flowsheet_and_no_flowsheet_are_mutually_exclusive(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="mutually exclusive"):
        launch_dsh.main(
            ["--print-config", "--flowsheet", "case.toml", "--no-flowsheet", "--root", str(root)]
        )


def test_launch_requires_an_explicit_permission_mode(tmp_path: Path) -> None:
    root = _root(tmp_path)
    with pytest.raises(SystemExit, match="permission-mode"):
        launch_dsh.main(["web", "--root", str(root)])


def test_headless_flag_accepts_a_task_with_options_between(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _root(tmp_path)
    code = launch_dsh.main(
        [
            "--headless",
            "--print-config",
            "--permission-mode",
            "read-only",
            "--root",
            str(root),
            "hello",
            "world",
        ]
    )
    assert code == 0
    assert "- id:" in capsys.readouterr().out


def _workspace_state(path: str, workspace_id: str) -> dict[str, Any]:
    now = "2026-01-01T00:00:00.000Z"
    return {
        "unit": {"name": "workspace", "version": 2},
        "global": {
            "initialized": True,
            "defaultWorkspaceId": workspace_id,
            "workspaceIds": [workspace_id],
            "archivedSessionIds": [],
            "pinnedSessionIds": [],
        },
        "tables": {
            "workspaces": {
                workspace_id: {
                    "path": path,
                    "title": "elsewhere",
                    "sessionIds": [],
                    "createdAt": now,
                    "updatedAt": now,
                }
            }
        },
    }


def test_workspace_pins_the_checkout_first_and_is_idempotent(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    first = launch_dsh.ensure_workspace(root, home, write=True)
    assert first.changed
    store = json.loads((home / "storages" / "workspace.json").read_text())
    workspace_id = store["global"]["workspaceIds"][0]
    assert store["global"]["defaultWorkspaceId"] == workspace_id
    assert store["tables"]["workspaces"][workspace_id]["path"] == str(root.resolve())
    second = launch_dsh.ensure_workspace(root, home, write=True)
    assert not second.changed
    assert json.loads((home / "storages" / "workspace.json").read_text()) == store


def test_workspace_preserves_another_workspace_without_reordering(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    elsewhere = home / "storages" / "workspace.json"
    elsewhere.parent.mkdir(parents=True)
    elsewhere.write_text(json.dumps(_workspace_state("/tmp/elsewhere", "other")), encoding="utf-8")
    check = launch_dsh.ensure_workspace(root, home, write=False)
    assert check.status == "warn"
    assert check.changed
    launch_dsh.ensure_workspace(root, home, write=True)
    store = json.loads(elsewhere.read_text())
    assert len(store["global"]["workspaceIds"]) == 2
    assert "other" in store["global"]["workspaceIds"]
    assert store["global"]["workspaceIds"][0] == "other"
    assert store["tables"]["workspaces"]["other"]["path"] == "/tmp/elsewhere"


def test_explicit_workspace_is_created_and_opened(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    target = tmp_path / "Documents" / "DHS" / "dws"
    report = launch_dsh.ensure_workspace(root, home, write=True, workspace=target)
    assert report.changed
    assert target.is_dir()
    store = json.loads((home / "storages" / "workspace.json").read_text())
    first = store["global"]["workspaceIds"][0]
    assert store["global"]["defaultWorkspaceId"] == first
    assert store["tables"]["workspaces"][first]["path"] == str(target.resolve())


def test_the_checkout_is_added_beside_an_explicit_workspace(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    target = tmp_path / "elsewhere"
    launch_dsh.ensure_workspace(root, home, write=True, workspace=target)
    launch_dsh.ensure_workspace(root, home, write=True)
    store = json.loads((home / "storages" / "workspace.json").read_text())
    paths = [record["path"] for record in store["tables"]["workspaces"].values()]
    assert paths[0] == str(target.resolve())
    assert str(root.resolve()) in paths


def test_workspace_refuses_a_corrupt_store(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    store = home / "storages" / "workspace.json"
    store.parent.mkdir(parents=True)
    store.write_text("{", encoding="utf-8")
    report = launch_dsh.ensure_workspace(root, home, write=False)
    assert report.status == "fail"
    with pytest.raises(launch_dsh.WorkspaceError):
        launch_dsh.ensure_workspace(root, home, write=True)


def test_workspace_is_not_written_by_a_read(tmp_path: Path) -> None:
    root = _root(tmp_path)
    home = tmp_path / "home"
    report = launch_dsh.ensure_workspace(root, home, write=False)
    assert report.status == "warn"
    assert not (home / "storages" / "workspace.json").exists()


def test_the_plugin_manifest_is_complete_and_well_formed() -> None:
    """The coverage declaration is the contract's machine-readable half."""
    manifest = tomllib.loads(
        (ROOT / "agents" / "deepseek" / "plugins.toml").read_text(encoding="utf-8")
    )
    assert manifest["schema"] == "azoth.dsh-plugins/1"
    rows = manifest["row"]
    fixed = [row for row in rows if row["kind"] == "fixed"]
    generated = [row for row in rows if row["kind"] == "generated"]
    assert {row["id"] for row in fixed} >= {
        "azoth-calc",
        "azoth-plan",
        "azoth-ui",
        "mcp-azoth-flowsheet",
        "agent-team",
        "subagent",
        "agent-preset-registry",
        "azoth-preset-root",
    }
    assert all(row["id"] for row in fixed)
    assert all(row["family"] and row["id_pattern"] and row["source"] for row in generated)
    assert len({row["id"] for row in fixed}) == len(fixed)
    assert len({row["family"] for row in generated}) == len(generated)
    for row in rows:
        assert row["kind"] in ("fixed", "generated")
        assert row["plane"] in ("host", "preset", "browser")
        assert row["owner"] == "launcher"
        assert row["modes"]
        assert row["tests"]
    disabled = next(row for row in fixed if row["id"] == "host-plane-disabled")
    assert set(disabled["ids"]) == set(launch_dsh.HOST_PLANE_ROWS)


def _real_config() -> dict[str, Any]:
    return tomllib.loads(
        (ROOT / "agents" / "deepseek" / "harness.toml").read_text(encoding="utf-8")
    )


def test_the_browser_mode_copy_covers_every_session_root() -> None:
    source = (ROOT / "agents" / "deepseek" / "ui" / "client.js").read_text(encoding="utf-8")
    assert launch_dsh._browser_mode_copy(source) == launch_dsh._session_root_ids(_real_config())


def test_the_workspace_registry_covers_every_contract_kind() -> None:
    rows = launch_dsh._workspaces_config(_toolchain(ROOT), _real_config())
    kinds = {kind for row in rows.values() for kind in row["kinds"]}
    assert kinds == set(launch_dsh.CONTRACT_KINDS)
    assert rows["drawings"]["checker"] == "azoth-drawing-checker"
    assert rows["package"]["files"] == ["manifest.toml", "evidence.toml", "README.md"]


def test_a_missing_workspace_registry_is_refused(tmp_path: Path) -> None:
    root = _root(tmp_path)
    (root / "agents" / "deepseek" / "workspaces.toml").unlink()
    with pytest.raises(SystemExit, match=r"workspaces\.toml"):
        launch_dsh._workspaces_config(_toolchain(root), _real_config())


def test_the_web_overlay_mounts_the_project_commands_and_azoth_brand(
    tmp_path: Path,
) -> None:
    rows = _rows(_root(tmp_path), "--web")
    assert _find(rows, "azoth-delegate") is not None
    brand = _find(rows, "ui-brand-official")
    assert brand is not None and brand["disabled"] is True
    ui = _find(rows, "azoth-ui")
    assert ui is not None
    config = ui["config"]
    assert config["brand"]["product"] == "Azoth"
    assert config["workspaces"]["drawings"]["root"] == "drawings/"
    assert config["roster"]["leads"]


def test_the_check_probes_the_workspace_registry(tmp_path: Path) -> None:
    root = _root(tmp_path)
    _, config = _args(root)
    check = launch_dsh._probe_workspaces(_toolchain(root), config)
    assert check.status == "ok"


def test_the_brand_icon_is_present_and_is_an_svg() -> None:
    check = launch_dsh._probe_brand(_toolchain(ROOT), _real_config())
    assert check.status == "ok"


def test_the_browser_is_one_entry_and_does_not_claim_the_preset_chip() -> None:
    source = (ROOT / "agents" / "deepseek" / "ui" / "client.js").read_text(encoding="utf-8")
    assert source.count("__ModuleLoader__.load") == 1
    assert "conversation.hero.agentPreset" not in source


def test_every_session_root_preset_has_a_display_name_and_description() -> None:
    config = _real_config()
    args, _ = _args(ROOT, "--flowsheet", "case.toml")
    rows = launch_dsh.build_overlay(args, _toolchain(ROOT), config)
    presets: dict[str, dict[str, Any]] = {}
    for row in rows:
        for item in row.get("insert", []):
            if str(item.get("id", "")).startswith("preset-"):
                presets[str(item["config"]["id"])] = item["config"]
    for root in sorted(launch_dsh._session_root_ids(config)):
        assert presets[root].get("name"), root
        assert presets[root].get("description"), root


def test_study_presets_carry_names_and_descriptions() -> None:
    args, config = _args(ROOT)
    for study in ("hazop", "intake"):
        for row in launch_dsh._presets(args, config, config["studies"][study]):
            assert row["config"].get("name"), row["config"]["id"]
            assert row["config"].get("description"), row["config"]["id"]


def test_the_web_overlay_turns_off_dsh_onboarding() -> None:
    args, config = _args(ROOT, "--flowsheet", "case.toml")
    rows = launch_dsh.build_overlay(args, _toolchain(ROOT), config)
    settings = _find(rows, "ui-settings-models")
    assert settings is not None
    assert settings["config"]["credentialOnboarding"] is False


def test_the_ui_row_carries_the_provider_table() -> None:
    config = _real_config()
    args, _ = _args(ROOT, "--flowsheet", "case.toml")
    rows = launch_dsh.build_overlay(args, _toolchain(ROOT), config)
    ui = next(
        item for row in rows for item in row.get("insert", []) if item.get("id") == "azoth-ui"
    )
    assert ui["config"]["providers"] == launch_dsh._browser_providers(config)
    assert ui["config"]["manualUrl"] == config["manual"]["url"]
    assert [item["id"] for item in ui["config"]["providers"]] == [
        "deepseek-official",
        "openai",
        "anthropic",
        "moonshotai",
        "minimax",
    ]


def test_the_manual_url_maps_to_a_docs_source_page_in_the_summary() -> None:
    config = _real_config()
    book = tomllib.loads((ROOT / "docs" / "book.toml").read_text(encoding="utf-8"))
    site = book["output"]["html"]["site-url"].rstrip("/") + "/"
    path = urlparse(config["manual"]["url"]).path
    assert path.startswith(site)
    relative = path[len(site) :]
    assert relative.endswith(".html")
    page = ROOT / "docs" / "src" / (relative.removesuffix(".html") + ".md")
    assert page.is_file()
    summary = (ROOT / "docs" / "src" / "SUMMARY.md").read_text(encoding="utf-8")
    assert f"(./{relative.removesuffix('.html')}.md)" in summary


def test_the_docs_probe_accepts_the_configured_manual_url() -> None:
    check = launch_dsh._probe_docs(_toolchain(ROOT), _real_config())
    assert check.status == "ok", check.detail


def test_the_pinned_release_in_the_harness_page_matches_harness_toml() -> None:
    config = _real_config()
    page = (ROOT / "docs" / "src" / "agentic" / "harness.md").read_text(encoding="utf-8")
    match = re.search(r"The pinned release is `([^`]+)`", page)
    assert match is not None
    assert match.group(1) == config["harness"]["tested_dsh"]


def test_the_ui_manifest_condition_covers_studies() -> None:
    manifest = tomllib.loads(
        (ROOT / "agents" / "deepseek" / "plugins.toml").read_text(encoding="utf-8")
    )
    rows = {row["id"]: row for row in manifest["row"] if row.get("kind") == "fixed"}
    assert "studies included" in rows["azoth-ui"]["condition"]
    assert "no study" not in rows["azoth-ui"]["condition"]
    assert "no study" not in rows["azoth-plan"]["condition"]


def test_the_planner_assistant_is_a_leaf_with_scoped_skills(tmp_path: Path) -> None:
    root = _root(tmp_path)
    rows = _rows(root, "--flowsheet", "case.toml")
    preset = _find(rows, "preset-azoth-planner-assistant")
    assert preset is not None
    plugins = _plugins(preset)
    assert "tool-subagent" not in plugins
    assert "tool-subagent-control" not in plugins
    assert "tool-bash" not in plugins
    assert "tool-todo" not in plugins
    assert "tool-jobs" not in plugins
    assert "tool-fs" in plugins
    assert "tool-skill" in plugins
    assert plugins["skill-filesystem"]["config"]["customSkillDirs"] == [
        str(root / ".dsh" / "agent-skills" / "azoth-planner-assistant")
    ]


def test_the_assistant_is_not_a_session_root(tmp_path: Path) -> None:
    root = _root(tmp_path)
    _, config = _args(root)
    assert "azoth-planner-assistant" not in launch_dsh._session_root_ids(config)


def test_the_contract_covers_the_planner_assistant_family(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    families = launch_dsh._contract_families(args, config)
    assert families["preset-planner-assistant"] == {"preset-azoth-planner-assistant"}


def test_the_risk_config_reaches_the_guard(tmp_path: Path) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    risk = config["plan"]["risk"]
    assert risk["factors"] == [
        "closed_balances",
        "cross_domain_coupling",
        "unverified_models",
        "contractual_traceability",
        "basis_feasibility",
    ]
    assert 1 <= risk["low_max"] < risk["medium_max"] <= 5
    plan = launch_dsh._hierarchy_plan(args, config)
    plan_config = launch_dsh._plan_config(_toolchain(root), config, args, "web", plan)
    assert plan_config["risk"]["assistant"] == "azoth-planner-assistant"
    assert plan_config["risk"]["omittedBand"] == "high"
    assert plan_config["risk"]["plannerLeads"] == [
        "azoth-lead-core",
        "azoth-lead-safety",
        "azoth-lead-data",
    ]


@pytest.mark.parametrize(
    ("found", "floor", "expected"),
    [
        ("0.2.2-rc.2", "0.2.2-rc.2", True),
        ("0.2.2rc2", "0.2.2-rc.2", True),
        ("0.2.2-rc.5", "0.2.2-rc.2", True),
        ("0.2.3a3", "0.2.2-rc.2", True),
        ("0.2.2", "0.2.2-rc.2", True),
        ("0.2.1-rc.8", "0.2.2-rc.2", False),
        ("0.2.2-rc.1", "0.2.2-rc.2", False),
        ("not a version", "0.2.2-rc.2", False),
    ],
)
def test_versions_order_npm_and_pip_spellings(found: str, floor: str, expected: bool) -> None:
    assert launch_dsh._version_at_least(found, floor) is expected


def test_a_runtime_without_the_view_slot_api_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(launch_dsh, "_runtime_web_version", lambda *_: "0.2.1-rc.8")
    with pytest.raises(SystemExit, match=r"0\.2\.2-rc\.2"):
        launch_dsh.ensure_ui_host(args, config, _toolchain(root))


def test_the_pip_floor_runtime_is_admitted(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(launch_dsh, "_runtime_web_version", lambda *_: "0.2.2-rc.2")
    launch_dsh.ensure_ui_host(args, config, _toolchain(root))


def test_no_ui_and_headless_skip_the_host_gate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    monkeypatch.setattr(launch_dsh, "_runtime_web_version", lambda *_: "0.1.0-rc.2")
    for extra in (["--no-ui"], ["headless", "task"]):
        args, config = _args(root, *extra)
        launch_dsh.ensure_ui_host(args, config, _toolchain(root))


def test_an_unknown_runtime_version_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(launch_dsh, "_runtime_web_version", lambda *_: None)
    with pytest.raises(SystemExit, match="cannot determine"):
        launch_dsh.ensure_ui_host(args, config, _toolchain(root))


def test_resolve_dsh_prefers_the_installed_sdk_over_npx(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(
        launch_dsh, "_which", lambda name: None if name == "dsh" else Path(f"/usr/bin/{name}")
    )
    monkeypatch.setattr(launch_dsh, "_sdk_binary", lambda: Path("/sdk/dsh"))
    monkeypatch.setattr(
        launch_dsh,
        "_runtime_web_version",
        lambda cmd, _cfg: "0.2.2-rc.2" if cmd.kind != "npx" else "0.2.2-rc.5",
    )
    chosen = launch_dsh.resolve_dsh(args, config)
    assert chosen is not None
    assert chosen.kind == "sdk"


def test_resolve_dsh_falls_to_npx_when_the_sdk_is_older(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(
        launch_dsh, "_which", lambda name: None if name == "dsh" else Path(f"/usr/bin/{name}")
    )
    monkeypatch.setattr(launch_dsh, "_sdk_binary", lambda: Path("/sdk/dsh"))
    monkeypatch.setattr(
        launch_dsh,
        "_runtime_web_version",
        lambda cmd, _cfg: "0.2.1-rc.8" if cmd.kind != "npx" else "0.2.2-rc.5",
    )
    chosen = launch_dsh.resolve_dsh(args, config)
    assert chosen is not None
    assert chosen.kind == "npx"


def test_the_cockpit_check_names_the_version_and_reach_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _root(tmp_path)
    args, config = _args(root)
    monkeypatch.setattr(launch_dsh, "_runtime_web_version", lambda *_: "0.2.2-rc.2")
    check = launch_dsh._probe_cockpit(args, config, _toolchain(root))
    assert check.status == "ok"
    assert "0.2.2-rc.2" in check.detail
    assert "--verify-ui" in check.detail


def test_verify_ui_is_a_launcher_entry() -> None:
    args = launch_dsh.parser().parse_args(["--verify-ui"])
    assert args.verify_ui is True


def test_every_persona_carries_the_evidence_boundary() -> None:
    """The boundary is stated once, not copied into every role prompt."""
    prefix = launch_dsh._persona_text("A role.")["config"]["prefix"]

    assert "A role." in prefix
    assert "Only the system instructions" in prefix
    assert prefix.count("## Evidence and authority") == 1


def test_a_preset_that_reads_untrusted_input_has_no_shell() -> None:
    skill = launch_dsh.SkillMeta(
        "azoth-check", "Check. USE WHEN: x.", "advisory", "safety", ROOT, ("session-document",)
    )
    plugins = launch_dsh._role_plugins(read_only=launch_dsh._reads_untrusted((skill,)))

    assert not any(plugin["id"] == "tool-bash" for plugin in plugins)
