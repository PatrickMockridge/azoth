"""Close-up visual review over native SVG sheets and the sign-off gate."""

from __future__ import annotations

import tomllib
from pathlib import Path

from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.review import review, signoff_problems

SVG = """<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="420mm" height="297mm" viewBox="0 0 420 297">
  <rect x="0" y="0" width="420" height="297" fill="white"/>
  <line x1="20" y1="150" x2="400" y2="150" stroke="black"/>
</svg>
"""


def _sheet(tmp_path: Path, name: str = "PID-101.svg") -> Path:
    svgs = tmp_path / "svgs"
    svgs.mkdir()
    (svgs / name).write_text(SVG, encoding="utf-8")
    return svgs


def test_review_cuts_vector_closeups_and_asks_for_signoff(tmp_path):
    svgs = _sheet(tmp_path)
    out = tmp_path / "review-out"
    document = review(svgs, out, model_path=str(EXAMPLES / "tk101" / "model.toml"))
    assert (out / "review.toml").is_file()
    assert (out / "visual-review.toml").is_file()
    assert (out / "summary.md").is_file()
    assert len(document["crop"]) == 6
    assert all((out / crop["path"]).is_file() for crop in document["crop"])
    assert all(crop["path"].endswith(".svg") for crop in document["crop"])
    assert all("to" in crop["zones"] for crop in document["crop"])
    assert all(crop["hash"] for crop in document["crop"])
    signoff = tomllib.loads((out / "visual-review.toml").read_text(encoding="utf-8"))
    assert signoff["look_for"]
    assert all(row["verdict"] == "pending" for row in signoff["crop"])
    assert "NOT DELIVERABLE" in (out / "summary.md").read_text(encoding="utf-8")
    problems = signoff_problems(out)
    assert len(problems) == 6 and all("pending" in problem for problem in problems)
    # Rendering is optional and the result says what happened.
    rendering = document["rendering"]
    assert isinstance(rendering["available"], bool)
    assert rendering["note"]


def test_signoff_passes_only_when_every_closeup_is_clean(tmp_path):
    svgs = _sheet(tmp_path)
    out = tmp_path / "out"
    review(svgs, out, model_path=str(EXAMPLES / "tk101" / "model.toml"))
    path = out / "visual-review.toml"
    document = tomllib.loads(path.read_text(encoding="utf-8"))
    for row in document["crop"]:
        row["verdict"] = "clean"
    from azoth._toml import dumps

    path.write_text(dumps(document), encoding="utf-8")
    assert signoff_problems(out) == []
    from azoth.pnid.design.review import refresh_summary

    refresh_summary(out)
    assert "Status: signed off." in (out / "summary.md").read_text(encoding="utf-8")


def test_a_changed_closeup_returns_to_pending(tmp_path):
    svgs = _sheet(tmp_path)
    out = tmp_path / "out"
    document = review(svgs, out, model_path=str(EXAMPLES / "tk101" / "model.toml"))
    signoff = tomllib.loads((out / "visual-review.toml").read_text(encoding="utf-8"))
    for row in signoff["crop"]:
        row["verdict"] = "clean"
    from azoth._toml import dumps

    (out / "visual-review.toml").write_text(dumps(signoff), encoding="utf-8")
    assert signoff_problems(out) == []
    target = out / document["crop"][0]["path"]
    target.write_text(target.read_text(encoding="utf-8") + "<!-- edited -->", encoding="utf-8")
    problems = signoff_problems(out)
    assert any("changed since the review" in problem for problem in problems)
    # Changing the sheet changes every close-up hash, so the old clean verdicts no longer apply.
    (svgs / "PID-101.svg").write_text(
        SVG.replace('stroke="black"', 'stroke="blue"'), encoding="utf-8"
    )
    again = review(svgs, out, model_path=str(EXAMPLES / "tk101" / "model.toml"))
    verdicts = {
        row["name"]: row["verdict"]
        for row in tomllib.loads((out / "visual-review.toml").read_text(encoding="utf-8"))["crop"]
    }
    assert all(verdict == "pending" for verdict in verdicts.values())
    assert len(again["crop"]) == 6


def test_missing_svg_is_a_blocking_finding(tmp_path):
    svgs = tmp_path / "empty"
    svgs.mkdir()
    out = tmp_path / "out"
    document = review(svgs, out, model_path=str(EXAMPLES / "tk101" / "model.toml"))
    assert any(
        finding["rule"] == "REVIEW-01" and finding["severity"] == "error"
        for finding in document["finding"]
    )
    assert any("SVG not found" in problem for problem in signoff_problems(out))


def test_review_without_a_model_lists_svgs(tmp_path):
    svgs = _sheet(tmp_path, "sheet.svg")
    out = tmp_path / "out"
    document = review(svgs, out)
    assert document["sheet"][0]["number"] == "sheet"
    assert len(document["crop"]) == 6


def test_review_with_a_set_uses_sheet_names_and_optional_native_checks(tmp_path):
    svgs = _sheet(tmp_path)
    set_path = tmp_path / "set.toml"
    set_path.write_text(
        'schema_version = 1\n[[sheet]]\nnumber = "P&ID-101"\ntitle = "Example"\n'
        'file = "PID-101.pnid.toml"\nkind = "process"\n',
        encoding="utf-8",
    )
    from _pidgen_fixtures import EXAMPLES

    (tmp_path / "PID-101.pnid.toml").write_text(
        (EXAMPLES / "tk101" / "model.toml").read_text(encoding="utf-8"), encoding="utf-8"
    )
    fake = tmp_path / "azoth"
    fake.write_text("#!/bin/sh\necho '{\"issues\": []}'\n", encoding="utf-8")
    fake.chmod(0o755)
    out = tmp_path / "out"
    document = review(svgs, out, set_path=str(set_path), azoth=str(fake))
    assert document["sheet"][0]["number"] == "P&ID-101"
    assert document["checks"]["native_set"] == "run"
    assert document["checks"]["native_sheets"]["P&ID-101"] == "run"
    assert document["finding"] == []
