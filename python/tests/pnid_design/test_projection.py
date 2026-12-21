"""Projection from the design model to the native editable P&ID document."""

import tomllib

import pytest
from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.model import load, load_raw
from azoth.pnid.design.project import project_model, project_set, zone_of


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


def _set(name):
    model = load(EXAMPLES / name / "model.toml")
    projected = project_set(model)
    docs = {number: tomllib.loads(text) for number, text in projected.documents.items()}
    return model, projected, docs


def test_c201_projects_to_a_numbered_legend_and_three_sheets():
    _, projected, docs = _set("c201")
    assert projected.legend_number == "P&ID-000"
    assert list(docs) == ["P&ID-000", "P&ID-101", "P&ID-102", "P&ID-103"]
    assert [docs[number]["title_block"]["sheet"] for number in docs] == [
        "1 OF 4",
        "2 OF 4",
        "3 OF 4",
        "4 OF 4",
    ]
    manifest = tomllib.loads(projected.set_toml)
    assert manifest["schema_version"] == 1
    assert [row["number"] for row in manifest["sheet"]] == list(docs)
    assert manifest["sheet"][0]["kind"] == "legend"


def test_multi_sheet_connectors_pair_with_references_and_zones():
    _, _, docs = _set("c201")
    process = {n: d for n, d in docs.items() if n != "P&ID-000"}
    connectors = {}
    for number, document in process.items():
        for item in document["items"]:
            if item.get("off_page"):
                ref = item["off_page"]
                assert ref["ref_drawing"] in process
                assert item["attrs"]["PartnerZone"]
                connectors[(number, ref["number"])] = (item, document)
    assert connectors
    for number, document in process.items():
        for item in document["items"]:
            ref = item.get("off_page")
            if not ref:
                continue
            partner_item, _ = connectors[(ref["ref_drawing"], ref["ref_connector"])]
            partner_ref = partner_item["off_page"]
            assert partner_ref["ref_drawing"] == number
            assert partner_ref["ref_connector"] == ref["number"]
            assert partner_item["dexpi_class"].startswith("FlowIn") != item[
                "dexpi_class"
            ].startswith("FlowIn")
            expected = zone_of(
                partner_item["x"],
                partner_item["y"],
                process[ref["ref_drawing"]]["width"],
                process[ref["ref_drawing"]]["height"],
            )
            assert item["attrs"]["PartnerZone"] == expected
            if "Pipe" in item["dexpi_class"]:
                assert item["attrs"]["LineNumber"] == partner_item["attrs"]["LineNumber"]


def test_multi_sheet_documents_are_structurally_complete():
    _, _, docs = _set("b503")
    for document in docs.values():
        items = {item["id"]: item for item in document["items"]}
        ports = {
            item["id"]: {port["name"] for port in item.get("ports", [])}
            for item in document["items"]
        }
        ids = (
            set(items)
            | {bubble["id"] for bubble in document["bubbles"]}
            | {trip["id"] for trip in document["trips"]}
        )
        for pipe in document["pipes"]:
            assert pipe["from_item"] in items
            assert pipe["to_item"] in items
            assert pipe["from_port"] in ports[pipe["from_item"]]
            assert pipe["to_port"] in ports[pipe["to_item"]]
        for signal in document["signals"]:
            assert signal["source"] in ids
            assert signal["target"] in ids
        for item in document["items"]:
            assert 0.0 <= item["x"] <= document["width"]
            assert 0.0 <= item["y"] <= document["height"]
        if document.get("meta_attrs", {}).get("azoth.legend") == "true":
            assert document["pipes"] == []
            assert document["title_block"]["title"] == "Legend and drawing index"
        signalled = {s["source"] for s in document["signals"]} | {
            s["target"] for s in document["signals"]
        }
        if document.get("meta_attrs", {}).get("azoth.legend") != "true":
            for item in document["items"]:
                if item["dexpi_class"] in (
                    "FlowInSignalOffPageConnector",
                    "FlowOutSignalOffPageConnector",
                ):
                    assert item["id"] in signalled


def test_legend_document_lists_the_set_and_used_symbols():
    _, _, docs = _set("c201")
    legend = docs["P&ID-000"]
    text = "\n".join(note["text"] for note in legend["notes"])
    assert "LEGEND AND DRAWING INDEX" in text
    assert "P&ID-101" in text and "P&ID-102" in text and "P&ID-103" in text
    assert "SYMBOLS" in text
    assert "INSTRUMENT LETTERS" in text
    assert legend["meta_attrs"] == {"azoth.legend": "true"}
    assert legend["title_block"]["drawing_no"] == "P&ID-000"
    assert legend["items"]


def test_single_sheet_design_has_no_legend_unless_asked():
    model = load(EXAMPLES / "tk101" / "model.toml")
    projected = project_set(model)
    assert projected.legend_number is None
    assert list(projected.documents) == ["P&ID-101"]
    model.legend = True
    projected = project_set(model)
    assert projected.legend_number == "P&ID-000"
    assert tomllib.loads(projected.documents["P&ID-101"])["title_block"]["sheet"] == "2 OF 2"


def test_set_projection_is_deterministic():
    model = load(EXAMPLES / "c201" / "model.toml")
    first = project_set(model)
    second = project_set(model)
    assert first.set_toml == second.set_toml
    assert first.documents == second.documents
