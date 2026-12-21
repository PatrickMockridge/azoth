"""The design-to-knowledge-graph gold file."""

from __future__ import annotations

import tomllib

from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.gold import gold_document, gold_toml, main
from azoth.pnid.design.legend import LEGEND_NUMBER
from azoth.pnid.design.model import load


def test_gold_document_names_tags_feeds_locations_and_loops():
    model = load(EXAMPLES / "tk101" / "model.toml")
    document = gold_document(model)
    assert document["feeds_scope"] == "equipment"
    assert document["project"] == model.project
    tags = set(document["tag"])
    assert {equipment.tag for equipment in model.equipment} <= tags
    assert {instrument.tag for instrument in model.instruments} <= tags
    assert document["sheet"] == ["P&ID-101"]
    assert ["TK-101", "P-101A"] in document["feed"] or ["TK-101", "P-101B"] in document["feed"]
    placed = {row["tag"]: row["equipment"] for row in document["instrument_at"]}
    assert placed
    assert all(tag in tags for tag in placed)
    assert document["loops"]
    for loop in document["loops"]:
        assert loop["key"] and loop["members"]


def test_multi_sheet_gold_omits_the_legend():
    model = load(EXAMPLES / "c201" / "model.toml")
    document = gold_document(model, legend=LEGEND_NUMBER)
    assert LEGEND_NUMBER not in document["sheet"]
    assert len(document["sheet"]) == 3


def test_gold_toml_round_trips_and_cli_writes(tmp_path):
    model = load(EXAMPLES / "tk101" / "model.toml")
    parsed = tomllib.loads(gold_toml(model))
    assert parsed["instrument_at"][0]["tag"]
    out = tmp_path / "gold.toml"
    assert main([str(EXAMPLES / "tk101" / "model.toml"), "-o", str(out)]) == 0
    assert tomllib.loads(out.read_text(encoding="utf-8"))["project"] == model.project
