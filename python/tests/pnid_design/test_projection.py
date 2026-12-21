"""Projection from the design model to the native editable P&ID document."""

import tomllib

import pytest
from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.model import load, load_raw
from azoth.pnid.design.project import project_model


def _projected(name="tk101"):
    model = load(EXAMPLES / name / "model.toml")
    text = project_model(model)
    return tomllib.loads(text)


def test_tk101_projects_to_a_complete_native_document():
    document = _projected()
    assert document["schema_version"] == 1
    assert document["id"] == "P&ID-101"
    assert document["width"] == pytest.approx(863.6)
    assert document["height"] == pytest.approx(558.8)
    tags = {item.get("tag") for item in document["items"]}
    assert {"TK-101", "P-101A", "P-101B", "LV-101", "FV-201", "XV-103", "PSV-101"} <= tags
    assert {"LT-101", "LIC-101", "TT-101", "TIC-101", "FIC-201", "FT-201"} <= {
        bubble["tag"] for bubble in document["bubbles"]
    }
    assert len(document["pipes"]) > 0
    assert len(document["actuations"]) == 3
    assert len(document["signals"]) > 0
    assert document["doc_attrs"]["azoth.design.project"] == "Example plant"


def test_every_pipe_connects_existing_ports():
    document = _projected()
    items = {item["id"]: item for item in document["items"]}
    ports = {
        item["id"]: {port["name"] for port in item.get("ports", [])} for item in document["items"]
    }
    for pipe in document["pipes"]:
        assert pipe["from_item"] in items
        assert pipe["to_item"] in items
        assert pipe["from_port"] in ports[pipe["from_item"]], pipe
        assert pipe["to_port"] in ports[pipe["to_item"]], pipe


def test_every_bubble_is_inside_the_sheet_and_signals_resolve():
    document = _projected()
    ids = (
        {item["id"] for item in document["items"]}
        | {bubble["id"] for bubble in document["bubbles"]}
        | {trip["id"] for trip in document["trips"]}
    )
    for bubble in document["bubbles"]:
        assert 0.0 <= bubble["x"] <= document["width"]
        assert 0.0 <= bubble["y"] <= document["height"]
        if bubble.get("attached_to"):
            assert bubble["attached_to"] in ids or bubble["attached_to"] in {
                pipe["id"] for pipe in document["pipes"]
            }
    for signal in document["signals"]:
        assert signal["source"] in ids, signal
        assert signal["target"] in ids, signal


def test_projection_is_deterministic():
    model = load(EXAMPLES / "tk101" / "model.toml")
    assert project_model(model) == project_model(model)


def test_multi_sheet_requires_a_sheet_choice():
    model = load(EXAMPLES / "c201" / "model.toml")
    with pytest.raises(ValueError, match="multi-sheet"):
        project_model(model)


def test_projection_refuses_to_parse_json_as_a_model(tmp_path):
    path = tmp_path / "model.json"
    path.write_text('{"project": "not toml", "title": "x"}', encoding="utf-8")
    with pytest.raises(tomllib.TOMLDecodeError):
        load_raw(path)
