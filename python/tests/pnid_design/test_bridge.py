"""The DeepSeek Harness bridge for the P&ID design engine."""

import json

from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design import bridge


def test_rules_and_symbol_answers():
    listed = bridge.run("rules", {"list": True})
    assert listed["kind"] == "rules"
    assert any(topic["rules"] and "CV-02" in topic["rules"] for topic in listed["topics"])
    one = bridge.run("rules", {"rule_id": "CV-02"})
    assert one["kind"] == "rules" and "CV-02" in one["text"]
    symbol = bridge.run("symbol", {"kind": "control_valve", "type": "ball"})
    assert symbol["symbol"] == "valves/bodies/ball valves/actuators/diaphragm"
    unknown = bridge.run("rules", {"rule_id": "ZZ-99"})
    assert unknown["kind"] == "error" and unknown["error"]["type"] == "RuleNotFound"


def test_check_returns_findings_and_the_assumption_register():
    result = bridge.run("check", {"model": str(EXAMPLES / "tk101" / "model.toml")})
    assert result["kind"] == "check"
    assert result["ok"] is True
    assert result["counts"]["sheets"] == 1
    assert result["basis"]
    assert all({"where", "rule", "reason"} <= set(row) for row in result["basis"])


def test_check_refuses_a_missing_or_invalid_model(tmp_path):
    missing = bridge.run("check", {"model": str(tmp_path / "nope.toml")})
    assert missing["kind"] == "error" and missing["error"]["type"] == "ModelInvalid"
    bad = tmp_path / "bad.design.toml"
    bad.write_text('schema_version = "0.1"\nproject = ""\n', encoding="utf-8")
    refused = bridge.run("check", {"model": str(bad)})
    assert refused["kind"] == "error" and refused["error"]["type"] == "ModelInvalid"


def test_project_set_writes_sheets_manifest_and_lists(tmp_path):
    out = tmp_path / "set"
    result = bridge.run(
        "project",
        {"model": str(EXAMPLES / "c201" / "model.toml"), "set": True, "out": str(out)},
    )
    assert result["kind"] == "project" and result["set"] is True
    assert [row["number"] for row in result["sheets"]] == [
        "P&ID-000",
        "P&ID-101",
        "P&ID-102",
        "P&ID-103",
    ]
    assert (out / "set.toml").is_file()
    assert (out / "lists.toml").is_file()
    assert (out / "PID-101.pnid.toml").is_file()
    assert (out / "lists" / "connector-list.csv").is_file()


def test_lists_and_single_sheet_projection(tmp_path):
    lists = bridge.run("lists", {"model": str(EXAMPLES / "tk101" / "model.toml")})
    assert lists["kind"] == "lists"
    assert set(lists["lists"]) == {"equipment", "line", "instrument", "valve", "connector"}
    single = bridge.run("project", {"model": str(EXAMPLES / "tk101" / "model.toml")})
    assert single["kind"] == "project" and single["set"] is False
    assert "P&ID-101" in single["toml"]
    refused = bridge.run("project", {"model": str(EXAMPLES / "c201" / "model.toml")})
    assert refused["kind"] == "error" and refused["error"]["type"] == "ProjectRefused"


def test_bridge_main_writes_one_json_envelope(capsys):
    assert bridge.main(["--action", "version", "--args-json", "{}"]) == 0
    envelope = json.loads(capsys.readouterr().out)
    assert envelope["schema"] == "azoth.pid/1"
    assert envelope["kind"] == "version"
    assert bridge.main(["--action", "bogus", "--args-json", "{}"]) == 2
    error = json.loads(capsys.readouterr().out)
    assert error["kind"] == "error" and error["error"]["type"] == "UsageError"
