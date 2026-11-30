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
    for name in ("agents/engineer-checker.md", "agents/engineer-originator.md"):
        claude = ROOT / ".claude" / name
        opencode = ROOT / ".opencode" / name
        assert claude.read_bytes() == opencode.read_bytes(), name
    command = ROOT / ".claude" / "commands" / "engineer-pair.md"
    twin = ROOT / ".opencode" / "commands" / "engineer-pair.md"
    assert command.read_bytes() == twin.read_bytes()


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
