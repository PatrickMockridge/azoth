"""The five set lists generated from the design model."""

import csv

from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.lists import FIELDS, HEADERS, build_lists, lists_document, write_csv
from azoth.pnid.design.model import load


def _tables(name):
    model = load(EXAMPLES / name / "model.toml")
    return model, build_lists(model)


def test_the_five_lists_are_built_from_one_model():
    model, tables = _tables("c201")
    assert set(tables) == {"equipment", "line", "instrument", "valve", "connector"}
    assert len(tables["equipment"]) == len(model.equipment)
    assert {row["tag"] for row in tables["equipment"]} == {e.tag for e in model.equipment}
    assert len(tables["line"]) == len(model.lines)
    assert len(tables["instrument"]) == len(model.instruments)
    assert all(row["sheet"] for row in tables["equipment"])
    assert all(row["sheets"] for row in tables["line"])
    assert any(row["kind"] == "line" for row in tables["connector"])


def test_connector_list_names_both_drawings_and_zones():
    _, tables = _tables("c201")
    rows = [row for row in tables["connector"] if row["kind"] == "line"]
    assert rows
    for row in rows:
        assert row["line_number"]
        assert row["to_sheet"] and row["from_sheet"]
        assert row["to_sheet"] != row["from_sheet"]
        assert row["to_zone"] and row["from_zone"]
        assert row["leaving_towards"] and row["arriving_from"]


def test_instrument_index_mounts_taps_loops_and_interlocks():
    _, tables = _tables("c201")
    by_tag = {row["tag"]: row for row in tables["instrument"]}
    assert by_tag["FT-201"]["mounted_on"].startswith("line ")
    assert "F-201" in by_tag["FT-201"]["loop"]
    assert by_tag["TIC-203"]["interlock"] or any(row["interlock"] for row in tables["instrument"])


def test_csv_files_carry_the_headers(tmp_path):
    _, tables = _tables("c201")
    written = write_csv(tables, tmp_path)
    assert {path.name for path in written} == {
        "equipment-list.csv",
        "line-list.csv",
        "instrument-index.csv",
        "valve-list.csv",
        "connector-list.csv",
    }
    for name, rows in tables.items():
        path = next(p for p in written if p.name.startswith(name))
        with path.open(encoding="utf-8-sig", newline="") as handle:
            table = list(csv.reader(handle))
        assert table[0] == HEADERS[name]
        assert len(table) - 1 == len(rows)
        assert set(rows[0]) == set(FIELDS[name]) if rows else True


def test_lists_document_is_toml_serialisable():
    import tomllib

    from azoth._toml import dumps

    model, tables = _tables("b503")
    text = dumps(lists_document(model, tables))
    parsed = tomllib.loads(text)
    assert parsed["schema_version"] == 1
    assert len(parsed["equipment"]) == len(model.equipment)
