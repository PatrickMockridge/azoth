"""The DeepSeek Harness bridge for the plant-data tools."""

from __future__ import annotations

import json
from pathlib import Path

import _mass_synth as synth

from azoth.plant_data import bridge

FIXTURES = Path(__file__).resolve().parent / "fixtures"


def test_version_and_unknown_action(capsys):
    assert bridge.main(["--action", "version", "--args-json", "{}"]) == 0
    envelope = json.loads(capsys.readouterr().out)
    assert envelope["schema"] == "azoth.plant/1" and envelope["kind"] == "version"
    assert bridge.main(["--action", "bogus", "--args-json", "{}"]) == 2
    error = json.loads(capsys.readouterr().out)
    assert error["error"]["type"] == "UsageError"


def test_streams_and_draft_actions(tmp_path):
    synth.make_plant(tmp_path, days=1)
    streams = bridge.run("streams", {"kg": str(tmp_path / "topology.toml")})
    assert streams["kind"] == "streams"
    assert any(row["description"] == "TK-1 -> product to storage" for row in streams["streams"])

    model = tmp_path / "model.toml"
    draft = bridge.run(
        "draft",
        {
            "kg": str(tmp_path / "topology.toml"),
            "tags": str(tmp_path / "tags.csv"),
            "data": str(tmp_path / "history.csv"),
            "out": str(model),
        },
    )
    assert draft["kind"] == "draft" and draft["wrote"] == str(model)
    assert draft["todo"] and model.is_file()
    missing = bridge.run("draft", {"kg": str(tmp_path / "topology.toml")})
    assert missing["kind"] == "error" and missing["error"]["type"] == "UsageError"


def test_check_run_note_actions(tmp_path):
    from azoth.plant_data.balance.model import load_model, save_model

    synth.make_plant(tmp_path, fault=None, days=5)
    model = tmp_path / "model.toml"
    bridge.run(
        "draft",
        {
            "kg": str(tmp_path / "topology.toml"),
            "tags": str(tmp_path / "tags.csv"),
            "data": str(tmp_path / "history.csv"),
            "out": str(model),
        },
    )
    not_ready = bridge.run("check", {"model": str(model)})
    assert not_ready["kind"] == "check" and not_ready["ok"] is False and not_ready["problems"]
    completed = load_model(model)
    synth.complete_model(completed)
    save_model(completed, model)
    assert bridge.run("check", {"model": str(model)})["ok"] is True
    out = tmp_path / "results"
    ran = bridge.run("run", {"model": str(model), "out": str(out)})
    assert ran["kind"] == "run" and ran["incidents"] == 0
    assert Path(ran["report"]).is_file()
    assert Path(ran["results"]).is_file()
    assert ran["provenance"]["kind"] == "application-extension"
    noted = bridge.run("note", {"results": str(out), "text": "Planned rate change."})
    assert noted["kind"] == "note" and noted["notes"] == ["Planned rate change."]
    cleared = bridge.run("note", {"results": str(out), "clear": True})
    assert cleared["notes"] == []


def test_kg_actions(tmp_path):
    work = tmp_path / "work"
    extract = work / "extract"
    extract.mkdir(parents=True)
    for path in sorted((FIXTURES / "kg" / "mini_plant" / "extract").glob("*.toml")):
        (extract / path.name).write_bytes(path.read_bytes())
    out = tmp_path / "kg"
    built = bridge.run("kg-build", {"work": str(work), "out": str(out), "plant_name": "Mini"})
    assert built["kind"] == "kg-build" and built["ok"] is True
    for key in ("graph", "index", "summary", "qa_report"):
        assert Path(built[key]).is_file()
    queried = bridge.run(
        "kg-query",
        {
            "kg": str(out),
            "command": "downstream",
            "args": ["TK-100"],
            "equipment": True,
            "json": True,
        },
    )
    labels = {item["label"] for item in queried["payload"]["items"]}
    assert "TK-200" in labels
    text = bridge.run("kg-query", {"kg": str(out), "command": "loops"})
    assert text["kind"] == "kg-query" and text["text"]


def test_kg_native_and_eval_actions(tmp_path):
    from azoth.pnid.design.gold import gold_toml
    from azoth.pnid.design.model import load as load_design
    from azoth.pnid.design.project import project_model

    model = load_design(
        Path(__file__).resolve().parents[3]
        / "databank"
        / "pidgen"
        / "examples"
        / "tk101"
        / "model.toml"
    )
    native = tmp_path / "sheet.pnid.toml"
    native.write_text(project_model(model), encoding="utf-8")
    out = tmp_path / "kg"
    built = bridge.run(
        "kg-native", {"drawing": str(native), "out": str(out), "plant_name": "TK-101"}
    )
    assert built["kind"] == "kg-native" and built["ok"] is True
    gold = tmp_path / "gold.toml"
    gold.write_text(gold_toml(model), encoding="utf-8")
    scored = bridge.run("kg-eval", {"kg": str(out), "gold": str(gold)})
    assert scored["kind"] == "kg-eval"
    assert scored["result"]["tags"]["precision"] == 1.0
    assert scored["result"]["loops"]["recall"] == 1.0


def test_boiler_action(tmp_path):
    from azoth.plant_data.boiler.simulation import generate

    sim = tmp_path / "sim"
    generate(sim, seed=7, days=2)
    out = tmp_path / "audit"
    result = bridge.run(
        "boiler",
        {
            "export": str(sim / "historian.csv"),
            "config": str(sim / "audit_config.toml"),
            "out": str(out),
        },
    )
    assert result["kind"] == "boiler" and result["ok"] is True
    assert Path(result["report"]).is_file()
    assert result["headlines"]
    missing = bridge.run("boiler", {"export": str(sim / "historian.csv")})
    assert missing["kind"] == "error" and missing["error"]["type"] == "UsageError"
