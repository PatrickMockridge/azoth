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


def test_project_set_writes_the_manifest_legend_and_lists(tmp_path, capsys):
    out = tmp_path / "c201"
    assert main(["project", str(EXAMPLES / "c201" / "model.toml"), "--set", "-o", str(out)]) == 0
    assert (out / "set.toml").is_file()
    assert (out / "lists.toml").is_file()
    assert (out / "PID-000.pnid.toml").is_file()
    assert (out / "PID-101.pnid.toml").is_file()
    assert (out / "PID-103.pnid.toml").is_file()
    assert {path.name for path in (out / "lists").glob("*.csv")} == {
        "equipment-list.csv",
        "line-list.csv",
        "instrument-index.csv",
        "valve-list.csv",
        "connector-list.csv",
    }
    assert "wrote 4 sheets" in capsys.readouterr().out


def test_project_sheet_selects_one_sheet_of_a_set(tmp_path, capsys):
    out = tmp_path / "sheet-102.pnid.toml"
    assert (
        main(
            [
                "project",
                str(EXAMPLES / "c201" / "model.toml"),
                "--sheet",
                "P&ID-102",
                "-o",
                str(out),
            ]
        )
        == 0
    )
    text = out.read_text(encoding="utf-8")
    assert '"P&ID-102"' in text
    assert '"3 OF 4"' in text


def test_project_multi_sheet_without_set_is_refused(capsys):
    assert main(["project", str(EXAMPLES / "c201" / "model.toml")]) == 1
    assert "multi-sheet" in capsys.readouterr().err


def test_lists_writes_toml_and_csv(tmp_path, capsys):
    out = tmp_path / "lists.toml"
    csv_dir = tmp_path / "csv"
    assert (
        main(
            [
                "lists",
                str(EXAMPLES / "c201" / "model.toml"),
                "-o",
                str(out),
                "--csv",
                str(csv_dir),
            ]
        )
        == 0
    )
    assert "schema_version = 1" in out.read_text(encoding="utf-8")
    assert (csv_dir / "equipment-list.csv").is_file()
    assert "wrote" in capsys.readouterr().out
