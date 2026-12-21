"""The design command surface."""

from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.cli import main


def test_rules_lookup_returns_the_rule_text(capsys):
    assert main(["rules", "CV-02"]) == 0
    output = capsys.readouterr().out
    assert "CV-02" in output and "**Why:**" in output


def test_rules_list_names_topics(capsys):
    assert main(["rules", "--list"]) == 0
    output = capsys.readouterr().out
    assert "control-valves.md" in output and "CV-02" in output


def test_symbol_lookup(capsys):
    assert main(["symbol", "--kind", "control_valve", "--type", "ball"]) == 0
    assert capsys.readouterr().out.strip() == "valves/bodies/ball valves/actuators/diaphragm"


def test_project_writes_native_toml(tmp_path, capsys):
    out = tmp_path / "tk101.pnid.toml"
    assert main(["project", str(EXAMPLES / "tk101" / "model.toml"), "-o", str(out)]) == 0
    text = out.read_text(encoding="utf-8")
    assert text.startswith("schema_version = 1")
    assert "P&ID-101" in text
    assert "wrote" in capsys.readouterr().out
