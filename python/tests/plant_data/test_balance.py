"""Mass balance: units, topology, reconciliation, faults, report and CLI."""

from __future__ import annotations

from pathlib import Path

import _mass_synth as synth
import numpy as np
import pandas as pd
import pytest

from azoth.plant_data.balance import result as fmt
from azoth.plant_data.balance.data import load_history, load_tags
from azoth.plant_data.balance.diagnose import detect, valve_evidence
from azoth.plant_data.balance.kg import extract_streams, load_graph
from azoth.plant_data.balance.model import check_model, draft_model, map_tag
from azoth.plant_data.balance.pipeline import run
from azoth.plant_data.balance.properties import density
from azoth.plant_data.balance.reconcile import Hypothesis
from azoth.plant_data.balance.report import write_report
from azoth.plant_data.balance.units import quantity_of, to_base

FIXTURES = Path(__file__).resolve().parent / "fixtures"


def test_units_are_recognised_and_converted():
    assert quantity_of("kg/h") == "mass_flow"
    assert quantity_of("m3/h") == "volume_flow"
    assert quantity_of("USGPM") == "volume_flow"
    assert quantity_of("kg/m3") == "density"
    assert quantity_of("wt%") == "fraction"
    assert quantity_of("degF") == "temperature"
    assert quantity_of("%") == "percent"
    assert to_base(1.0, "t/h") == pytest.approx(1000.0)
    assert to_base(100.0, "gpm") == pytest.approx(22.7124707)
    assert to_base(50.0, "wt%") == pytest.approx(0.5)
    assert to_base(212.0, "degF") == pytest.approx(100.0)
    assert to_base(1.0, "lb/h") == pytest.approx(0.45359237)


def test_water_density_matches_tables():
    assert float(density("water", 0, 20.0)) == pytest.approx(998.2, abs=0.1)
    assert float(density("water", 0, 60.0)) == pytest.approx(983.2, abs=0.1)


def test_linear_relation():
    rho = density("linear_wT", 0.5, 76.0, {"a": 1000, "b": 1100, "c": 0.00045, "Tref": 20})
    assert float(rho) == pytest.approx(1510.9, abs=0.5)


def test_density_relations_refuse_missing_parameters_and_out_of_domain():
    with pytest.raises(ValueError, match="requires parameters"):
        density("linear_wT", 0.5, 20.0, {"a": 1000, "b": 1100})
    with pytest.raises(ValueError, match="outside"):
        density("water", 0.0, 151.0)
    with pytest.raises(ValueError, match="outside"):
        density(
            "table",
            1.5,
            20.0,
            {"w": [0.0, 1.0], "T": [10.0, 30.0], "rho": [[1000.0, 999.0], [1100.0, 1098.0]]},
        )


def test_long_data_is_not_interpolated_across_bad_quality(tmp_path):
    t = pd.date_range("2025-01-01", periods=5, freq="10min", tz="UTC")
    df = pd.DataFrame(
        {"tag": "X", "timestamp": t, "value": [0, 10, 20, 30, 40], "quality": [0, 0, 2, 0, 0]}
    )
    df.to_csv(tmp_path / "h.csv", index=False)
    wide, info = load_history(tmp_path / "h.csv", grid="5min")
    assert info.shape == "long"
    x = wide["X"]
    assert x.iloc[1] == pytest.approx(5.0)
    assert np.isnan(x.loc[t[2]])
    assert np.isnan(x.loc[t[2] + pd.Timedelta("5min")])


def test_wide_data(tmp_path):
    t = pd.date_range("2025-01-01", periods=120, freq="1min")
    pd.DataFrame({"timestamp": t, "A": np.arange(120.0), "B": 1.0}).to_csv(
        tmp_path / "w.csv", index=False
    )
    wide, info = load_history(tmp_path / "w.csv", grid="10min")
    assert info.shape == "wide"
    assert wide["A"].iloc[0] == pytest.approx(4.5)


def test_topology_streams_and_mapping(tmp_path):
    synth.make_plant(tmp_path, days=1)
    g = load_graph(tmp_path / "topology.toml")
    streams = extract_streams(g)
    names = {s.describe() for s in streams}
    assert "TK-1 -> product to storage" in names
    prod = next(s for s in streams if s.dst_label == "product to storage")
    assert "FV-103" in prod.control_valves
    assert map_tag("FT-101", ["FIC-101"], {"FIC-101.PV", "FIC-101.OP", "FIC-101.SP"}) == [
        "FIC-101.PV"
    ]


def _model(tmp_path, **kw):
    synth.make_plant(tmp_path, **kw)
    g = load_graph(tmp_path / "topology.toml")
    tags = load_tags(tmp_path / "tags.csv")
    data_tags = set(pd.read_csv(tmp_path / "history.csv", usecols=["tag"])["tag"].unique())
    m = draft_model(g, tags, data_tags, "history.csv", "tags.csv", "topology.toml")
    todo = check_model(m, data_tags)
    assert any("TODO" in t for t in todo)
    m = synth.complete_model(m)
    assert check_model(m, data_tags) == []
    return m


def test_clean_plant_closes_and_raises_no_incident(tmp_path):
    m = _model(tmp_path, fault=None)
    res = run(m, tmp_path / "out", base_dir=tmp_path)
    s = res["summary"]
    total = next(c for c in s["baseline_closure"] if c["constraint"].endswith("total mass"))
    assert abs(total["baseline_closure_pct"]) < 0.3
    assert total["within_stated_accuracy"]
    assert s["incidents"] == []


def test_volume_balance_misses_mass_balance_closes(tmp_path):
    m = _model(tmp_path, fault=None, days=15)
    s = run(m, tmp_path / "out", base_dir=tmp_path)["summary"]
    v = s["volume_vs_mass"][0]
    assert abs(v["mass_gap_pct"]) < 0.3
    assert v["volume_in_m3h"] > 0 and v["volume_out_m3h"] > 0


def test_product_meter_error_is_found_and_sized(tmp_path):
    m = _model(tmp_path, fault="product_meter_low", size=0.15)
    s = run(m, tmp_path / "out", base_dir=tmp_path)["summary"]
    assert len(s["incidents"]) == 1
    inc = s["incidents"][0]
    assert "FI-103" in inc["verdict"] and "low" in inc["verdict"]
    assert inc["magnitude"] == pytest.approx(-0.15, rel=0.3)
    assert pd.Timestamp(inc["onset_estimate"]) < pd.Timestamp("2025-01-19 12:00", tz="UTC")


def test_real_loss_is_told_from_a_meter_error_by_the_valve(tmp_path):
    m = _model(tmp_path, fault="leak", size=150.0)
    s = run(m, tmp_path / "out", base_dir=tmp_path)["summary"]
    assert len(s["incidents"]) == 1
    inc = s["incidents"][0]
    assert inc["verdict"].startswith("Real loss")
    assert inc["magnitude"] == pytest.approx(150.0, rel=0.3)


def test_analyzer_error_opens_only_the_component_balance(tmp_path):
    m = _model(tmp_path, fault="product_analyzer_high", size=0.6)
    s = run(m, tmp_path / "out", base_dir=tmp_path)["summary"]
    assert len(s["incidents"]) == 1
    assert "AI-103" in s["incidents"][0]["verdict"]


def test_report_is_written(tmp_path):
    m = _model(tmp_path, fault=None, days=15)
    res = run(m, tmp_path / "out", base_dir=tmp_path)
    md, html = write_report(res, tmp_path / "out")
    assert html.parent == tmp_path / "out" and md.parent.name == "supporting_files"
    assert md.exists() and html.exists()
    assert "data:image/png;base64" in html.read_text(encoding="utf-8")


def test_valve_check_needs_flow_to_follow_the_valve():
    rng = np.random.default_rng(1)
    idx = pd.date_range("2024-01-01", periods=20 * 24 * 60, freq="1min")
    pos = pd.Series(50 + np.cumsum(rng.normal(0, 0.02, len(idx))), index=idx)
    base = ("2024-01-01", "2024-01-15")
    controlled = pd.Series(10 + rng.normal(0, 0.05, len(idx)), index=idx)
    assert not valve_evidence(controlled, pos, base, "2024-01-17", "2024-01-19")["usable"]
    follows = 0.2 * pos + pd.Series(rng.normal(0, 0.05, len(idx)), index=idx)
    ev = valve_evidence(follows, pos, base, "2024-01-17", "2024-01-19")
    assert ev["usable"] and ev["r2"] > 0.5


def test_a_long_change_is_capped_and_does_not_hide_the_next():
    rng = np.random.default_rng(2)
    idx = pd.date_range("2024-01-01", periods=80 * 24, freq="1h", tz="UTC")
    x = rng.normal(0, 1.0, len(idx))
    t = np.arange(len(idx)) / 24
    x[(t >= 20)] += 8.0
    x[(t >= 55) & (t < 60)] += 8.0
    R = pd.DataFrame({"c": x}, index=idx)
    h = Hypothesis(
        key="bias:c",
        label="bias c",
        kind="bias",
        variable="c",
        envelope="e",
        signature=np.array([1.0]),
    )
    _det, inc = detect(R, [h], {}, (idx[0], idx[14 * 24]), max_alarm_days=10)
    assert inc[0].persisting
    starts = [(i.start - idx[0]) / pd.Timedelta("1D") for i in inc]
    assert any(54 <= s <= 57 for s in starts), starts


def test_results_toml_has_the_fixed_format(tmp_path):
    m = _model(tmp_path, fault="product_meter_low", size=0.15)
    out = tmp_path / "out"
    out.mkdir()
    (out / "supporting_files").mkdir()
    (out / "supporting_files" / "results.toml").write_text("stale", encoding="utf-8")
    (out / "supporting_files" / "chart_detection.png").write_bytes(b"stale")
    res = run(m, out, base_dir=tmp_path)
    write_report(res, out)
    r = fmt.read(out)
    fmt.validate(r)
    assert r["schema_version"] == fmt.SCHEMA_VERSION and r["tool"] == "mass-balance"
    assert set(fmt.TOP_KEYS) <= set(r)
    assert r["provenance"]["kind"] == "application-extension"
    assert r["provenance"]["registered_calculations"] == ["eos.water_phase"]
    assert r["model"]["plant"] == m["plant"] and r["inputs"]["history_sha256"]
    assert r["summary"]["incidents"] == 1
    f = r["findings"][0]
    assert f["id"] == r["incidents"][0]["id"] == "mass-balance-1"
    assert f["kind"] == "meter_bias" and f["category"] == "Instrument error"
    assert "FI-103" in f["tags"] and f["checks"]
    for t in (f["start"], f["end"], r["baseline"]["start"], r["data_quality"]["start"]):
        assert "T" in t and pd.Timestamp(t).tzinfo is not None
    assert set(r["drift"]) == set(fmt.DRIFT_KEYS)
    top = sorted(x.name for x in out.iterdir())
    assert top == ["mass_balance_report.html", "supporting_files"]
    assert set(r["files"]) <= set(fmt.OUTPUT_FILES) and "mass_balance_report.html" in r["files"]
    assert (out / "supporting_files" / "README.txt").is_file()
    assert (out / "supporting_files" / "results.xlsx").is_file()


def test_takeaways_name_the_instrument_and_the_action(tmp_path):
    m = _model(tmp_path, fault="product_meter_low", size=0.15)
    out = tmp_path / "out"
    write_report(run(m, out, base_dir=tmp_path), out)
    r = fmt.read(out)
    assert r["takeaways"][0].startswith("**In normal operation")
    err = [t for t in r["takeaways"] if t.startswith("**Instrument error")]
    assert len(err) == 1 and "FI-103" in err[0] and " low " in err[0]
    assert any("FI-103" in a for a in r["actions"])
    html = (out / "mass_balance_report.html").read_text(encoding="utf-8")
    assert (
        html.index("Key takeaways")
        < html.index("Actions")
        < html.index("Incidents")
        < html.index("Technical details")
    )


def test_a_real_loss_leads_the_actions(tmp_path):
    m = _model(tmp_path, fault="leak", size=150.0)
    out = tmp_path / "out"
    write_report(run(m, out, base_dir=tmp_path), out)
    r = fmt.read(out)
    assert any(t.startswith("**Real loss of material") for t in r["takeaways"])
    assert r["actions"][0].startswith(("Walk down", "Look for a leak"))


def test_a_clean_run_still_has_every_key(tmp_path):
    m = _model(tmp_path, fault=None, days=15)
    run(m, tmp_path / "out", base_dir=tmp_path)
    r = fmt.read(tmp_path / "out")
    fmt.validate(r)
    assert r["findings"] == [] and r["incidents"] == [] and r["summary"]["findings"] == 0
    assert any(t.startswith("**No incidents") for t in r["takeaways"])
    assert r["actions"]


def test_an_engineers_note_is_added_to_the_report(tmp_path):
    from azoth.plant_data.cli import main as mb_main

    m = _model(tmp_path, fault=None, days=15)
    out = tmp_path / "out"
    write_report(run(m, out, base_dir=tmp_path), out)
    assert (
        mb_main(
            ["note", "--results", str(out), "The May 2 dip lines up with a planned rate change."]
        )
        == 0
    )
    r = fmt.read(out)
    assert r["engineer_notes"] == ["The May 2 dip lines up with a planned rate change."]
    assert "Engineer&#x27;s note" in (out / "mass_balance_report.html").read_text(encoding="utf-8")


def test_reads_a_pid_to_kg_graph(tmp_path):
    from azoth.plant_data.kg.build import build_graph, load_extractions

    fx = FIXTURES / "kg" / "mini_plant" / "extract"
    kg = build_graph(load_extractions(fx), "mini", "Mini plant", "mini.pdf")
    (tmp_path / "graph.toml").write_text(kg.to_toml(), encoding="utf-8")
    streams = extract_streams(load_graph(tmp_path / "graph.toml"))
    assert streams, "no streams extracted from the pid-to-kg fixture"


def test_model_round_trips_through_toml(tmp_path):
    from azoth.plant_data.balance.model import load_model, save_model

    m = _model(tmp_path, fault=None, days=1)
    path = tmp_path / "model.toml"
    save_model(m, path)
    assert load_model(path)["plant"] == m["plant"]
    assert (
        check_model(
            load_model(path),
            {
                "FIC-101.PV",
                "TI-101",
                "FI-102",
                "AI-102",
                "FI-103",
                "DI-103",
                "TI-103",
                "AI-103",
                "LIC-101.PV",
                "FV-103.POS",
            },
        )
        == []
    )


def test_cli_draft_check_run(tmp_path):
    from azoth.plant_data.cli import main as plant_main

    synth.make_plant(tmp_path, fault=None, days=5)
    model = tmp_path / "model.toml"
    assert (
        plant_main(
            [
                "draft",
                "--kg",
                str(tmp_path / "topology.toml"),
                "--tags",
                str(tmp_path / "tags.csv"),
                "--data",
                str(tmp_path / "history.csv"),
                "--out",
                str(model),
            ]
        )
        == 0
    )
    from azoth.plant_data.balance.model import load_model, save_model

    draft = load_model(model)
    synth.complete_model(draft)
    save_model(draft, model)
    assert plant_main(["check", "--model", str(model)]) == 0
    out = tmp_path / "results"
    assert plant_main(["run", "--model", str(model), "--out", str(out)]) == 0
    assert fmt.read(out)["summary"]["findings"] == 0
