"""Seeding a design model from a flowsheet and the provenance it carries."""

from __future__ import annotations

import tomllib

import pytest
from _pidgen_fixtures import EXAMPLES, ROOT

from azoth.pnid.design import elaborate
from azoth.pnid.design.model import Item, load, status_of
from azoth.pnid.design.profile import Profile
from azoth.pnid.design.project import project_model
from azoth.pnid.design.seed import seed_model, seed_toml

FLOWSHEETS = ROOT / "specs" / "flowsheets"


def test_demo_seed_derives_process_equipment_and_lines():
    model, report = seed_model(FLOWSHEETS / "demo.toml")
    tags = {equipment.tag: equipment.kind for equipment in model.equipment}
    assert tags == {"P-101": "pump-centrifugal", "F-101": "heater", "S-101": "drum"}
    assert report.equipment == 3 and report.lines == 5 and report.junctions == 1
    for equipment in model.equipment:
        assert equipment.status == "derived"
        assert equipment.origin.startswith("flowsheet:")
        assert status_of(equipment) == "derived"
    for line in model.lines:
        assert line.status == "derived"
        assert line.origin.startswith("flowsheet:")
        assert any("placeholder" in note for note in line.notes)
    assert any("placeholder" in hold for hold in model.holds)
    # The seeded model is valid and projects to a native sheet.
    document = tomllib.loads(project_model(model))
    assert {item.get("tag") for item in document["items"] if item.get("kind") == "equipment"} >= {
        "P-101",
        "F-101",
        "S-101",
    }


def test_mixer_junction_is_contracted_into_tees_on_the_main_line():
    model, report = seed_model(FLOWSHEETS / "examples" / "two_feed_mixer.toml")
    assert report.junctions == 1
    tees = [item.id for line in model.lines for item in line.items if item.kind == "tee"]
    assert tees and all(tee.startswith("mix1-T") for tee in tees)
    branch_ends = {line.to for line in model.lines if line.to.startswith("tee:")}
    assert branch_ends == {f"tee:{tee}" for tee in tees}


def test_valve_junction_becomes_an_inline_globe_valve():
    model, report = seed_model(FLOWSHEETS / "examples" / "pipe_and_valve.toml")
    assert report.junctions == 2
    valves = [item for line in model.lines for item in line.items if item.kind == "valve"]
    assert len(valves) == 1 and valves[0].type == "globe"
    assert valves[0].status == "derived"


def test_port_aliases_follow_pump_practice():
    model, _ = seed_model(FLOWSHEETS / "examples" / "compress_and_cool.toml")
    pump = next(e for e in model.equipment if e.kind == "compressor")
    assert {nozzle.id for nozzle in pump.nozzles} == {"suction", "discharge"}
    assert all(
        endpoint.split(":")[1] in {"suction", "discharge"}
        for line in model.lines
        for endpoint in (line.from_, line.to)
        if endpoint.startswith(pump.tag + ":")
    )


def test_flowsheet_control_philosophy_is_reported_not_invented(tmp_path):
    flowsheet = tmp_path / "controls.toml"
    flowsheet.write_text(
        'id = "flowsheets.controls"\nname = "Controls"\n'
        '[[inputs]]\nname = "feed"\ncomponents = ["methane"]\nn = 1.0\nz = [1.0]\n'
        "P = 1e5\nT = 300.0\n"
        '[[instances]]\nid = "hx"\nunit = "unit_ops.heater"\n'
        '[[connections]]\nfrom = "feed"\nto = "hx.inlet"\n'
        '[[connections]]\nfrom = "hx.outlet"\nto = "out"\n'
        '[[instruments]]\nid = "TIC-101"\n',
        encoding="utf-8",
    )
    model, report = seed_model(flowsheet)
    assert report.skipped_instruments == ["TIC-101"]
    assert model.instruments == []
    assert model.loops == []
    assert any("not seeded" in hold for hold in model.holds)


def test_unknown_units_are_reported_and_a_non_flowsheet_is_refused(tmp_path):
    flowsheet = tmp_path / "odd.toml"
    flowsheet.write_text(
        'name = "odd"\n[[instances]]\nid = "x"\nunit = "unit_ops.mystery"\n', encoding="utf-8"
    )
    model, report = seed_model(flowsheet)
    assert model.equipment == []
    assert any("x (unit_ops.mystery)" in entry for entry in report.unmapped_units)
    bad = tmp_path / "model.toml"
    bad.write_text('project = "x"\n', encoding="utf-8")
    with pytest.raises(ValueError, match="not an azoth flowsheet"):
        seed_model(bad)


def test_seed_toml_round_trips_and_is_marked_derived():
    text, report = seed_toml(FLOWSHEETS / "demo.toml")
    assert report.equipment == 3
    document = tomllib.loads(text)
    assert all(row["status"] == "derived" for row in document["equipment"])
    assert all(row["origin"].startswith("flowsheet:") for row in document["lines"])


def test_status_inference_and_elaborated_proposals():
    model = load(EXAMPLES / "tk101" / "model.toml")
    derived = model.model_copy(deep=True)
    derived.equipment[0].origin = "flowsheet:unit"
    derived.equipment[0].status = None
    assert status_of(derived.equipment[0]) == "derived"
    assert status_of(Item(kind="valve", type="gate", origin="elaborate:test")) == "proposed"
    assert status_of(Item(kind="valve", type="gate")) == "confirmed"

    raw, _ = seed_model(FLOWSHEETS / "demo.toml")
    changes, _ = elaborate.elaborate(raw, Profile.load(raw.profile))
    assert changes
    added = [
        item
        for equipment in raw.equipment
        for nozzle in equipment.nozzles
        for item in nozzle.items
        if item.origin.startswith("elaborate:")
    ] + [item for line in raw.lines for item in line.items if item.origin.startswith("elaborate:")]
    assert added and all(item.status == "proposed" for item in added)
    for line in raw.lines:
        for item in line.items:
            if item.origin.startswith("elaborate:"):
                assert status_of(item) == "proposed"


def test_projection_records_provenance_attributes():
    model = load(EXAMPLES / "tk101" / "model.toml")
    model.equipment[0].origin = "flowsheet:unit"
    model.equipment[0].status = "derived"
    document = tomllib.loads(project_model(model))
    row = next(item for item in document["items"] if item.get("tag") == model.equipment[0].tag)
    assert row["attrs"]["AzothStatus"] == "derived"
    assert row["attrs"]["AzothOrigin"] == "flowsheet:unit"
