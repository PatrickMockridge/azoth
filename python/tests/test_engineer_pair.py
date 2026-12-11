"""The engineer pair's role contract and calibration ground truth.

The launcher test proves the presets are wired; this one holds the parts a role prompt can
drift from: the native twins stay identical to each other, the checker carries every check
the challenge names, and the synthetic first pass has one expected finding per recorded
defect.
"""

from __future__ import annotations

import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHECKS = [f"C{index}" for index in range(1, 13)]
PLAN_QUESTIONS = ["P1", "P2", "P3"]


def _read(relative: str) -> str:
    return (ROOT / relative).read_text(encoding="utf-8")


def test_the_native_twins_are_byte_identical() -> None:
    for name in (
        "agents/engineer-checker.md",
        "agents/engineer-originator.md",
        "agents/report-editor.md",
        "agents/data-scientist.md",
        "agents/data-visualiser.md",
    ):
        claude = ROOT / ".claude" / name
        opencode = ROOT / ".opencode" / name
        assert claude.read_bytes() == opencode.read_bytes(), name
    command = ROOT / ".claude" / "commands" / "engineer-pair.md"
    twin = ROOT / ".opencode" / "commands" / "engineer-pair.md"
    assert command.read_bytes() == twin.read_bytes()


def test_the_deliverable_experts_match_the_config() -> None:
    config = tomllib.loads(_read("agents/deepseek/harness.toml"))
    slugs = config["deliverables"]["experts"]
    assert slugs == [
        "report-editor",
        "data-scientist",
        "data-visualiser",
        "drawing-checker",
        "calculation-checker",
    ]
    ids = [config["presets"][slug]["id"] for slug in slugs]
    assert ids == [
        "azoth-report-editor",
        "azoth-data-scientist",
        "azoth-data-visualiser",
        "azoth-drawing-checker",
        "azoth-calculation-checker",
    ]
    for slug in slugs:
        assert slug in config["presets"]["engineer-checker"]["members"], slug
    checker = _read("agents/deepseek/prompts/engineer-checker.md")
    for preset_id in ids:
        assert preset_id in checker, preset_id
    native = _read(".claude/agents/engineer-checker.md")
    for name in (
        "report-editor",
        "data-scientist",
        "data-visualiser",
        "drawing-checker",
        "calculation-checker",
    ):
        assert name in native, name


def test_the_planner_carries_the_deliverable_stage() -> None:
    text = _read("agents/deepseek/prompts/planner.md")
    assert "## Deliverable" in text
    assert "{{experts}}" in text
    assert "| location | problem | correction |" in text


def test_every_expert_prompt_carries_its_finding_format() -> None:
    config = tomllib.loads(_read("agents/deepseek/harness.toml"))
    for slug, prefix in (
        ("report-editor", "E"),
        ("data-scientist", "A"),
        ("data-visualiser", "V"),
        ("drawing-checker", "G"),
        ("calculation-checker", "C"),
    ):
        text = _read(f"agents/deepseek/{config['presets'][slug]['prompt']}")
        assert f"{prefix}-nn" in text, slug
        assert "| location | problem | correction |" in text, slug
        assert "blocking" in text and "advisory" in text, slug
        assert "{{skills}}" in text, slug


def test_the_checker_carries_every_check_and_plan_question() -> None:
    for relative in (
        "agents/deepseek/prompts/engineer-checker.md",
        ".claude/agents/engineer-checker.md",
    ):
        text = _read(relative)
        for check in [*CHECKS, *PLAN_QUESTIONS]:
            assert check in text, f"{relative} does not name {check}"


def test_the_originator_never_signs_and_never_takes_the_root() -> None:
    for relative in (
        "agents/deepseek/prompts/engineer-originator.md",
        ".claude/agents/engineer-originator.md",
    ):
        text = _read(relative).lower()
        assert "do not sign" in text, relative
        assert "root session" in text, relative


def test_the_calibration_fixture_does_not_hand_over_the_answers() -> None:
    fixture = _read("agents/engineer/fixtures/asgard-first-pass.md")
    assert "What the checker should find" not in fixture
    assert "pseudo_component=False" in fixture
    assert "0.009999" in fixture
    assert "16.73" not in fixture, "the fixture must not state the Beggs-Brills answer"
    assert "84.538" in fixture


def test_every_expected_finding_names_a_prompt_check() -> None:
    findings = tomllib.loads(_read("agents/engineer/fixtures/expected-findings.toml"))["finding"]
    assert len(findings) == 9
    prompt = _read("agents/deepseek/prompts/engineer-checker.md")
    for finding in findings:
        assert finding["checks"], finding["id"]
        for check in finding["checks"]:
            assert check in CHECKS, f"{finding['id']} names {check}"
            assert check in prompt, f"{finding['id']} names a check the prompt omits"


def test_the_expected_findings_cover_the_recorded_defects() -> None:
    findings = tomllib.loads(_read("agents/engineer/fixtures/expected-findings.toml"))["finding"]
    text = " ".join(row["defect"] for row in findings)
    for phrase in (
        "pseudo_component=False",
        "C6+",
        "300 s",
        "both EOS miss",
        "84.538",
        "330 K",
        "0.009999",
        "mass_inventory",
        "16.73",
    ):
        assert phrase in text, phrase


def test_the_planner_assistant_carries_the_risk_contract() -> None:
    prompt = _read("agents/deepseek/prompts/planner-assistant.md")
    for phrase in (
        "closed_balances",
        "cross_domain_coupling",
        "unverified_models",
        "contractual_traceability",
        "basis_feasibility",
        "maximum",
        "VERDICT: pass",
        "VERDICT: hold",
        "A-nn",
        "headline: true",
        "do not do engineering",
        "do not rewrite",
        "delegate",
    ):
        assert phrase in prompt, phrase


def test_the_risk_rubric_matches_the_config_and_the_guard() -> None:
    config = tomllib.loads(_read("agents/deepseek/harness.toml"))
    risk = config["plan"]["risk"]
    assert risk["omitted_band"] == "high"
    assert 1 <= risk["low_max"] < risk["medium_max"] <= 5
    prompt = _read("agents/deepseek/prompts/planner.md")
    guard = _read("agents/deepseek/plugin/guard.js")
    assert "highest factor" in " ".join(prompt.split())
    for factor in risk["factors"]:
        assert factor in prompt, factor
        assert f"'{factor}'" in guard, factor


def test_the_assistant_covers_the_az_feed_09_defects() -> None:
    prompt = _read("agents/deepseek/prompts/planner-assistant.md")
    basis = _read("case-studies/azoth-feed-09/model/basis_solve.json")
    assert "8.176" in basis
    assert "8.18" in prompt
    assert "headline: true" in prompt
    assert "manual" in prompt
    assert "consistency" in prompt


def test_the_case_study_lessons_reach_the_skills_and_roles() -> None:
    leader = _read("agents/deepseek/prompts/leader.md").lower()
    specialist = _read("agents/deepseek/prompts/specialist.md").lower()
    reviewer = _read("agents/deepseek/prompts/reviewer.md").lower()
    run_calc = _read("skills/library/run-calculation/SKILL.md").lower()
    provenance = _read("skills/library/provenance-verification/SKILL.md").lower()
    report = _read("skills/reporting/final-report-writing-style/SKILL.md")
    for role in (leader, specialist):
        assert "transcribe" in role
        assert "closure" in role or "residual" in role
        assert "revision" in role
    assert "superseded" in reviewer
    assert "final artefact" in reviewer
    assert ("closure" in run_calc or "residual" in run_calc) and "transcribe" in run_calc
    assert "revision" in run_calc
    assert "superseded" in provenance and "final artefact" in provenance
    assert "Risk and assurance" in report
