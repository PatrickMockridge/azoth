"""Knowledge-graph build, query index, native round trip and CLI."""

from __future__ import annotations

import json
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest

from azoth.plant_data.kg.build import BuildError, build_graph, load_extractions
from azoth.plant_data.kg.cli import evaluate
from azoth.plant_data.kg.models import KnowledgeGraph, PageExtraction
from azoth.plant_data.kg.native import native_pages
from azoth.plant_data.kg.ocr import dedupe_runs, join_bubbles, tag_candidates, to_norm
from azoth.plant_data.kg.qa import run_qa
from azoth.plant_data.kg.store import Graph, write_sqlite
from azoth.plant_data.kg.summary import write_summary
from azoth.pnid.design.gold import gold_toml
from azoth.pnid.design.model import load as load_design
from azoth.pnid.design.project import project_model, project_set

FIXTURES = Path(__file__).resolve().parent / "fixtures"
ROOT = Path(__file__).resolve().parents[3]
EXAMPLES = ROOT / "databank" / "pidgen" / "examples"


@pytest.fixture(scope="module")
def mini_kg():
    pages = load_extractions(FIXTURES / "kg" / "mini_plant" / "extract")
    return build_graph(pages, "mini", "Mini plant", "mini.pdf")


@pytest.fixture(scope="module")
def mini_graph(mini_kg):
    return Graph(mini_kg)


def edges(kg, etype):
    return {(e.source, e.target) for e in kg.edges if e.type == etype}


def node(kg, nid):
    return next(n for n in kg.nodes if n.id == nid)


def codes(kg):
    return [i["code"] for i in kg.issues]


def page(n, dn, **kw):
    return PageExtraction.model_validate({"page": n, "sheet": {"drawing_number": dn}, **kw})


def test_graph_round_trips_through_toml(mini_kg):
    again = KnowledgeGraph.from_toml(mini_kg.to_toml())
    assert again.to_toml() == mini_kg.to_toml()


def test_no_build_errors(mini_kg):
    assert not [i for i in mini_kg.issues if i["severity"] == "error"]


def test_equipment_level_flow(mini_kg):
    feeds = edges(mini_kg, "FEEDS")
    assert ("TK-100", "P-101") in feeds
    assert ("P-101", "TK-200") in feeds
    assert ("P-101", "TK-100") in feeds
    assert ("BOUNDARY:RAW WATER SUPPLY", "TK-100") in feeds
    assert ("TK-200", "BOUNDARY:TO DISTRIBUTION") in feeds


def test_off_page_connectors_paired(mini_kg):
    flows = edges(mini_kg, "FLOWS_TO")
    assert ("P01.OPC1", "P02.OPC1") in flows
    assert node(mini_kg, "P01.OPC1").attributes["linked_to"] == "P02.OPC1"


def test_line_expansion_and_tee(mini_kg):
    flows = edges(mini_kg, "FLOWS_TO")
    assert ("P-101", "P01.L2.1") in flows
    assert ("P01.L2.2", "FT-101") in flows
    assert ("FV-101", "P01.L2.4") in flows
    assert ("P01.L2.2", "P01.L3.1") in flows


def test_measurements(mini_kg):
    meas = edges(mini_kg, "MEASURES")
    assert ("LT-200", "TK-100") in meas
    assert ("PI-102", "P01.L2.2") in meas
    assert ("FT-101", "P01.L2.2") in meas
    assert node(mini_kg, "FT-101").attributes["inline"] is True


def test_tag_normalized_and_merged(mini_kg):
    ids = {n.id for n in mini_kg.nodes}
    assert "FIC-101" in ids and "FIC 101" not in ids
    assert sum(1 for n in mini_kg.nodes if n.tag == "TK-100") == 1


def test_control_loop_with_relay(mini_kg):
    loop = node(mini_kg, "LOOP:F-101")
    a = loop.attributes
    assert loop.kind == "control"
    assert a["sensors"] == ["FT-101"]
    assert a["controllers"] == ["FIC-101"]
    assert a["final_elements"] == ["FV-101"]
    assert a["relays"] == ["FY-101"]
    assert ("FIC-101", "FV-101") in edges(mini_kg, "ACTUATES")


def test_cascade(mini_kg):
    assert ("LOOP:L-200", "LOOP:F-101") in edges(mini_kg, "CASCADES_TO")
    assert node(mini_kg, "LOOP:F-101").attributes["cascade_master"] == "LOOP:L-200"


def test_interlock_and_vfd(mini_kg):
    trip = node(mini_kg, "LOOP:L-201")
    assert trip.kind == "interlock"
    assert ("LSLL-201", "P-101") in edges(mini_kg, "TRIPS")
    vfd = node(mini_kg, "LOOP:S-101")
    assert vfd.attributes["final_elements"] == ["P-101"]


def test_single_instruments_are_not_loops(mini_kg):
    ids = {n.id for n in mini_kg.nodes}
    assert "LOOP:P-102" not in ids
    assert "LOOP:T-210" not in ids


def test_unresolved_reference_is_reported():
    p = page(
        1,
        "S-1",
        equipment=[{"id": "TK-1", "tag": "TK-1", "kind": "tank"}],
        lines=[{"id": "L1", "from": "TK-1", "to": "P-999"}],
    )
    kg = build_graph([p], "x", "x")
    assert [i["code"] for i in kg.issues if i["severity"] == "error"] == ["unresolved_reference"]


def test_signal_to_undeclared_bubble_creates_flagged_instrument():
    p = page(
        1,
        "S-1",
        instruments=[{"id": "LT-1", "tag": "LT-1"}],
        signals=[{"from": "LT-1", "to": "LIC-1"}],
    )
    kg = build_graph([p], "x", "x")
    assert any(n.id == "LIC-1" and n.confidence == 0.5 for n in kg.nodes)
    assert any(i["code"] == "implicit_instrument" for i in kg.issues)


def test_schema_rejects_bad_extractions():
    with pytest.raises(ValueError):
        PageExtraction.model_validate(
            {"page": 1, "lines": [{"id": "L1", "from": {"item": "A", "line": "B"}, "to": "C"}]}
        )
    with pytest.raises(ValueError):
        PageExtraction.model_validate(
            {"page": 1, "equipment": [{"id": "A", "kind": "tank"}, {"id": "A", "kind": "pump"}]}
        )
    with pytest.raises(ValueError):
        PageExtraction.model_validate(
            {"page": 1, "equipment": [{"id": "A", "kind": "tank", "bbox": [0, 0, 2, 2]}]}
        )


def test_load_reports_all_files(tmp_path):
    (tmp_path / "page_01.toml").write_text('page = 1\n[[equipment]]\nid = "A"\n', encoding="utf-8")
    (tmp_path / "page_02.toml").write_text("not = [valid", encoding="utf-8")
    with pytest.raises(BuildError) as exc:
        load_extractions(tmp_path)
    msg = str(exc.value)
    assert "page_01.toml" in msg and "page_02.toml" in msg


def test_off_page_pairing_is_one_to_one_and_respects_drawing_numbers():
    a = page(
        1,
        "PID-A",
        equipment=[{"id": "T1", "tag": "T-1", "kind": "tank"}],
        lines=[
            {"id": "L1", "line_number": "2-X-001", "from": "T1", "to": "O1"},
            {"id": "L2", "line_number": "2-X-002", "from": "T1", "to": "O2"},
        ],
        off_page_connectors=[
            {"id": "O1", "direction": "out", "other_drawing": "PID-B", "line_number": "2-X-001"},
            {"id": "O2", "direction": "out", "other_drawing": "PID-Z", "line_number": "2-X-002"},
        ],
    )
    b = page(
        2,
        "PID-B",
        equipment=[{"id": "T2", "tag": "T-2", "kind": "tank"}],
        lines=[{"id": "L1", "line_number": "2-X-001", "from": "I1", "to": "T2"}],
        off_page_connectors=[
            {"id": "I1", "direction": "in", "other_drawing": "PID-A", "line_number": "2-X-001"}
        ],
    )
    kg = build_graph([a, b], "t", "t")
    assert ("P01.O1", "P02.I1") in edges(kg, "FLOWS_TO")
    assert ("P01.O2", "P02.I1") not in edges(kg, "FLOWS_TO")
    assert [i["node"] for i in kg.issues if i["code"] == "unmatched_off_page"] == ["P01.O2"]


def test_off_page_line_number_overrides_wrong_flag_and_is_flagged():
    a = page(
        1,
        "D-007-0",
        equipment=[{"id": "T1", "tag": "T-1", "kind": "tank"}],
        lines=[{"id": "L1", "line_number": "400-RWW-H1", "from": "T1", "to": "O1"}],
        off_page_connectors=[
            {"id": "O1", "direction": "out", "other_drawing": "D-099", "line_number": "400-RWW-H1"}
        ],
    )
    b = page(
        2,
        "D-009-0",
        equipment=[{"id": "T2", "tag": "T-2", "kind": "tank"}],
        lines=[{"id": "L1", "line_number": "400-RWW-H1", "from": "I1", "to": "T2"}],
        off_page_connectors=[
            {"id": "I1", "direction": "in", "other_drawing": "D-007", "line_number": "400-RWW-H1"}
        ],
    )
    kg = build_graph([a, b], "t", "t")
    assert ("T-1", "T-2") in edges(kg, "FEEDS")
    assert "off_page_reference_mismatch" in codes(kg)


def test_revision_suffix_matches_drawing_number():
    a = page(
        1,
        "D-007-0",
        equipment=[{"id": "T1", "tag": "T-1", "kind": "tank"}],
        lines=[{"id": "L1", "from": "T1", "to": "O1"}],
        off_page_connectors=[{"id": "O1", "direction": "out", "other_drawing": "D-009"}],
    )
    b = page(
        2,
        "D-009-0",
        equipment=[{"id": "T2", "tag": "T-2", "kind": "tank"}],
        lines=[{"id": "L1", "from": "I1", "to": "T2"}],
        off_page_connectors=[{"id": "I1", "direction": "in", "other_drawing": "D-007"}],
    )
    kg = build_graph([a, b], "t", "t")
    assert ("T-1", "T-2") in edges(kg, "FEEDS")
    assert "off_page_reference_mismatch" not in codes(kg)


def test_same_tag_on_two_sheets_measuring_different_equipment_is_kept_apart():
    def sheet(n, tank):
        return page(
            n,
            f"S-{n}",
            equipment=[{"id": tank, "tag": tank, "kind": "tank"}],
            instruments=[{"id": "LIT", "tag": "LIT-0101", "measures": {"item": tank}}],
        )

    kg = build_graph([sheet(1, "TK-1"), sheet(2, "TK-2")], "t", "t")
    lit = [n.id for n in kg.nodes if n.tag == "LIT-0101"]
    assert sorted(lit) == ["LIT-0101@S-1", "LIT-0101@S-2"]
    assert "tag_reused" in codes(kg)


def test_same_tag_on_two_sheets_for_same_item_merges():
    def sheet(n):
        return page(
            n,
            f"S-{n}",
            equipment=[{"id": "TK-1", "tag": "TK-1", "kind": "tank"}],
            instruments=[{"id": "LIT", "tag": "LIT-0101", "measures": {"item": "TK-1"}}],
        )

    kg = build_graph([sheet(1), sheet(2)], "t", "t")
    assert [n.id for n in kg.nodes if n.tag == "LIT-0101"] == ["LIT-0101"]


def test_duplicate_tag_on_one_sheet_gets_separate_nodes_and_loops():
    p = page(
        1,
        "S-1",
        equipment=[
            {"id": "P1", "tag": "P-1", "kind": "pump"},
            {"id": "P2", "tag": "P-2", "kind": "pump"},
        ],
        instruments=[
            {"id": "A", "tag": "PI-0502", "measures": {"item": "P1"}},
            {"id": "B", "tag": "PI-0502", "measures": {"item": "P2"}},
        ],
    )
    kg = build_graph([p], "t", "t")
    assert {"PI-0502", "PI-0502#2"} <= {n.id for n in kg.nodes}
    assert "duplicate_tag" in codes(kg)
    assert not any(n.type == "ControlLoop" for n in kg.nodes)


def test_part_of_equipment_is_not_unconnected():
    p = page(
        1,
        "S-1",
        equipment=[
            {"id": "TK", "tag": "TK-1", "kind": "tank"},
            {"id": "AG", "tag": "AG-1", "kind": "agitator", "part_of": "TK"},
        ],
        lines=[{"id": "L1", "from": "B1", "to": "TK"}],
        boundaries=[{"id": "B1", "name": "FEED", "direction": "source"}],
        instruments=[{"id": "HS", "tag": "HS-A1"}],
        signals=[{"from": "HS", "to": "AG", "purpose": "control"}],
    )
    kg = build_graph([p], "t", "t")
    assert ("AG-1", "TK-1") in edges(kg, "PART_OF")
    assert not [i for i in run_qa(kg) if i["code"] == "equipment_not_connected"]
    loop = next(n for n in kg.nodes if n.type == "ControlLoop")
    assert loop.kind == "manual" and loop.attributes["final_elements"] == ["AG-1"]


def test_untagged_gauge_needs_function_not_invented_tag():
    p = page(
        1,
        "S-1",
        equipment=[{"id": "P1", "tag": "P-1", "kind": "pump"}],
        lines=[{"id": "L1", "from": "P1", "to": "B1"}],
        boundaries=[{"id": "B1", "name": "OUT", "direction": "sink"}],
        instruments=[{"id": "G", "function": "PI", "measures": {"line": "L1"}}],
    )
    kg = build_graph([p], "t", "t")
    g = node(kg, "P01.G")
    assert (
        g.tag is None
        and g.attributes["untagged"] is True
        and g.attributes["variable"] == "pressure"
    )


def test_valve_type_codes_are_not_loop_members():
    p = page(
        1,
        "S-1",
        equipment=[{"id": "T", "tag": "T-1", "kind": "tank"}],
        components=[
            {"id": "K", "tag": "KGV-1201", "kind": "knife_gate_valve"},
            {"id": "F", "tag": "FV-1201", "kind": "control_valve"},
        ],
        lines=[{"id": "L1", "from": "B1", "to": "T", "path": ["K", "F"]}],
        boundaries=[{"id": "B1", "name": "IN", "direction": "source"}],
        instruments=[
            {"id": "FT", "tag": "FT-1201", "measures": {"line": "L1"}},
            {"id": "FC", "tag": "FIC-1201", "location": "dcs"},
        ],
        signals=[{"from": "FT", "to": "FC"}, {"from": "FC", "to": "F", "purpose": "control"}],
    )
    kg = build_graph([p], "t", "t")
    loop = node(kg, "LOOP:F-1201")
    assert loop.attributes["final_elements"] == ["FV-1201"]
    assert "KGV-1201" not in {e.source for e in kg.edges if e.type == "MEMBER_OF"}


def test_panel_readouts_are_not_counted_as_sensors():
    p = page(
        1,
        "S-1",
        equipment=[{"id": "P", "tag": "PU-1", "kind": "pump"}],
        lines=[{"id": "L1", "from": "B1", "to": "P"}],
        boundaries=[{"id": "B1", "name": "IN", "direction": "source"}],
        instruments=[
            {"id": "SC", "tag": "SC-1"},
            {"id": "YI", "tag": "SI-1", "location": "main_panel"},
        ],
        signals=[{"from": "SC", "to": "P", "purpose": "control"}],
    )
    kg = build_graph([p], "t", "t")
    loop = node(kg, "LOOP:S-1")
    assert loop.attributes["variable"] == "speed/frequency"
    assert loop.attributes.get("readouts") == ["SI-1"] and not loop.attributes.get("sensors")


def test_pfd_flow_does_not_shadow_pid_detail():
    pfd = PageExtraction.model_validate(
        {
            "page": 1,
            "sheet": {"drawing_number": "G-1", "drawing_type": "pfd"},
            "equipment": [
                {"id": "A", "tag": "TK-1", "kind": "tank"},
                {"id": "PU", "kind": "pump"},
                {"id": "B", "tag": "TK-2", "kind": "tank"},
            ],
            "lines": [{"id": "L1", "from": "A", "to": "PU"}, {"id": "L2", "from": "PU", "to": "B"}],
        }
    )
    pid = page(
        2,
        "P-1",
        equipment=[
            {"id": "A", "tag": "TK-1", "kind": "tank"},
            {"id": "P", "tag": "P-1", "kind": "pump"},
            {"id": "B", "tag": "TK-2", "kind": "tank"},
        ],
        lines=[{"id": "L1", "from": "A", "to": "P"}, {"id": "L2", "from": "P", "to": "B"}],
    )
    kg = build_graph([pfd, pid], "t", "t")
    feeds = {(e.source, e.target): e.attributes.get("view") for e in kg.edges if e.type == "FEEDS"}
    assert ("TK-1", "P-1") in feeds and feeds[("TK-1", "P-1")] is None
    assert ("TK-1", "TK-2") not in feeds


def test_sqlite_views_and_traversal(mini_kg, mini_graph, tmp_path):
    db = tmp_path / "graph.sqlite"
    (tmp_path / "graph.toml").write_text(mini_kg.to_toml(), encoding="utf-8")
    write_sqlite(mini_kg, db)
    graph = Graph.load(tmp_path)
    assert graph.find("fic 101") == "FIC-101"
    ups = [n for n, _ in mini_graph.walk("FV-101", "up")]
    assert "P-101" in ups and "TK-100" in ups
    path = mini_graph.path("TK-100", "TK-200")
    assert path[0] == "TK-100" and path[-1] == "TK-200"
    import sqlite3

    con = sqlite3.connect(str(db))
    loops = dict(con.execute("SELECT loop, loop_type FROM loops").fetchall())
    assert loops["F-101"] == "control"
    flow = con.execute(
        "SELECT tag, measures_label FROM instruments WHERE tag = 'LT-200'"
    ).fetchone()
    assert flow == ("LT-200", "TK-100")
    assert con.execute("SELECT count(*) FROM equipment_flow").fetchone()[0] >= 4
    con.close()


def test_summary_mentions_key_facts(mini_kg):
    md = write_summary(mini_kg)
    assert "**P-101** (Transfer pump) → **TK-200** (Product tank)" in md
    assert "Cascade slave of L-200" in md
    assert 'in-line on 3"-PW-002' in md


def test_cli_build_and_query(tmp_path):
    work = tmp_path / "work"
    extract = work / "extract"
    extract.mkdir(parents=True)
    for path in sorted((FIXTURES / "kg" / "mini_plant" / "extract").glob("*.toml")):
        (extract / path.name).write_bytes(path.read_bytes())
    out = tmp_path / "kg"
    r = subprocess.run(
        [
            sys.executable,
            "-m",
            "azoth.plant_data.kg",
            "build",
            str(work),
            "--out",
            str(out),
            "--plant-name",
            "Mini",
        ],
        capture_output=True,
        text=True,
    )
    assert r.returncode == 0, r.stderr
    for name in ("graph.toml", "graph.sqlite", "summary.md", "qa_report.md"):
        assert (out / name).is_file()
    q = subprocess.run(
        [
            sys.executable,
            "-m",
            "azoth.plant_data.kg",
            "query",
            str(out),
            "downstream",
            "TK-100",
            "--equipment",
            "--json",
        ],
        capture_output=True,
        text=True,
    )
    assert q.returncode == 0, q.stderr
    labels = {item["label"] for item in json.loads(q.stdout)["items"]}
    assert "TK-200" in labels


def test_ocr_helpers():
    runs = [
        {"text": "FIT", "bbox": [0.500, 0.300, 0.520, 0.310], "conf": 0.9},
        {"text": "0502", "bbox": [0.498, 0.312, 0.522, 0.322], "conf": 0.95},
        {"text": "PI", "bbox": [0.700, 0.300, 0.712, 0.310], "conf": 0.9},
        {"text": "0501", "bbox": [0.300, 0.312, 0.322, 0.322], "conf": 0.9},
    ]
    texts = {r["text"] for r in join_bubbles(runs)}
    assert "FIT-0502" in texts and "PI-0501" not in texts
    cands = {
        c["text"]: c
        for c in tag_candidates(
            [
                {
                    "text": "660-TK-004 2ND STAGE CLEARWELL",
                    "bbox": [0.1, 0.1, 0.2, 0.12],
                    "conf": 0.9,
                },
                {"text": "FIT-0502", "bbox": [0.5, 0.3, 0.52, 0.32], "conf": 0.8},
                {"text": "FIT 0502", "bbox": [0.5, 0.3, 0.52, 0.32], "conf": 0.95},
                {"text": "PHASE 0 1200 GPM", "bbox": [0.1, 0.9, 0.3, 0.92], "conf": 0.9},
            ]
        )
    }
    assert "660-TK-004" in cands and cands["660-TK-004"]["equipment_like"]
    assert cands["FIT-0502"]["isa"] and cands["FIT-0502"]["conf"] == 0.95
    assert (
        len(
            dedupe_runs(
                [
                    {"text": "P-101", "bbox": [0.5, 0.5, 0.52, 0.51], "conf": 0.8},
                    {"text": "P-101", "bbox": [0.501, 0.5, 0.521, 0.51], "conf": 0.9},
                    {"text": "P-101", "bbox": [0.9, 0.9, 0.92, 0.91], "conf": 0.9},
                ]
            )
        )
        == 2
    )
    assert to_norm([100, 50, 200, 100], [1000, 500, 2400, 1900], 5000, 4000) == [
        0.22,
        0.1375,
        0.24,
        0.15,
    ]


def test_native_roundtrip_and_gold_eval(tmp_path):
    model = load_design(EXAMPLES / "tk101" / "model.toml")
    native = tmp_path / "sheet.pnid.toml"
    native.write_text(project_model(model), encoding="utf-8")
    pages = native_pages(native)
    assert len(pages) == 1
    kg = build_graph(pages, "tk101", "TK-101", str(native))
    assert not [i for i in kg.issues if i["severity"] == "error"]
    graph = Graph(kg)
    result = evaluate(graph, tomllib.loads(gold_toml(model)))
    assert result["tags"]["precision"] == 1.0
    assert result["tags"]["recall"] == 1.0
    assert result["flow"]["recall"] == 1.0
    assert result["instrument_placement"]["correct"] == result["instrument_placement"]["total"]
    assert result["loops"]["recall"] == 1.0


def test_native_set_reads_every_process_sheet(tmp_path):
    model = load_design(EXAMPLES / "c201" / "model.toml")
    projected = project_set(model)
    out = tmp_path / "set"
    out.mkdir()
    for number, text in projected.documents.items():
        stem = "".join(ch if ch.isalnum() or ch in "._-" else "" for ch in number)
        (out / f"{stem}.pnid.toml").write_text(text, encoding="utf-8")
    (out / "set.toml").write_text(projected.set_toml, encoding="utf-8")
    pages = native_pages(out / "set.toml")
    assert pages and all(p.sheet.drawing_type == "pid" for p in pages)
    kg = build_graph(pages, "c201", "C-201", str(out / "set.toml"))
    assert not [i for i in kg.issues if i["severity"] == "error"]


def test_pdf_module_states_its_optional_dependency(monkeypatch):
    from azoth.plant_data.kg import pdf

    assert "vector_text" in pdf.ROUTES
    monkeypatch.setattr(pdf, "pdfium", None)
    monkeypatch.setattr(pdf, "pdfium_c", None)
    with pytest.raises(ImportError, match="pypdfium2"):
        pdf._require_pdfium()


def test_module_entry_points(tmp_path, monkeypatch):
    import runpy

    for module in ("azoth.plant_data", "azoth.plant_data.kg"):
        monkeypatch.setattr(sys, "argv", [module, "--help"])
        with pytest.raises(SystemExit) as exc:
            runpy.run_module(module, run_name="__main__")
        assert exc.value.code == 0
