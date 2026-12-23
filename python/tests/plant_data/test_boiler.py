"""Boiler energy-efficiency audit: analysis, report, simulation and wording."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pandas as pd
import pytest

from azoth.plant_data.boiler.analysis import analyze
from azoth.plant_data.boiler.capital import recommendations, validate
from azoth.plant_data.boiler.cli import _config, _headline_lines, read_input
from azoth.plant_data.boiler.report import render_html, write_outputs
from azoth.plant_data.boiler.simulation import (
    CASES,
    DAY,
    TAGS,
    _drivers,
    _events,
    _physics,
    generate,
)
from azoth.plant_data.boiler.wording import describe

CFG = dict(hhv_btu_scf=1026, price_per_mmbtu=4.0, co2_kg_per_mmbtu=53.06, annual_hours=6000)


def case(event="excess_air", n=240):
    t = np.arange(n)
    s = 30 + 8 * np.sin(t / 4)
    gas = 1000 + 1250 * s
    base = t < n // 2
    event_mask = (t >= n // 2 + 12) & (t < n - 12)
    loss = 3800 * event_mask if event != "normal" else 0
    reference = gas if event == "meter_bias" else gas + loss
    d = pd.DataFrame(
        dict(
            timestamp=pd.date_range("2025-01-01", periods=n, freq="5min", tz="UTC"),
            baseline=base,
            steam_klb_h=s,
            net_steam_klb_h=s * 0.95,
            steam_psig=150.0,
            feedwater_f=220.0,
            feedwater_klb_h=s * 1.04,
            gas_scfh=gas + loss,
            reference_gas_scfh=reference,
            dry_o2_pct=3.0,
            co_ppm=15.0,
            stack_f=350.0,
            econ_gas_in_f=510.0,
            econ_water_out_f=265.0,
            firing_pct=20 + s,
            ambient_f=60.0,
            blowdown_klb_h=s * 0.04,
            condensate_klb_h=s * 0.7,
            makeup_klb_h=s * 0.3,
            deaerator_steam_klb_h=s * 0.05,
        )
    )
    if event in {"excess_air", "combined"}:
        d.loc[event_mask, "dry_o2_pct"] += 2
        d.loc[event_mask, "stack_f"] += 30
    if event in {"economizer", "combined"}:
        d.loc[event_mask, "econ_water_out_f"] -= 20
        d.loc[event_mask, "stack_f"] += 35
    if event == "condensate":
        d.loc[event_mask, "condensate_klb_h"] *= 0.7
        d.loc[event_mask, "makeup_klb_h"] *= 1.7
        d.loc[event_mask, "deaerator_steam_klb_h"] *= 1.5
    if event == "blowdown":
        d.loc[event_mask, "blowdown_klb_h"] *= 2
    return d, event_mask


@pytest.mark.parametrize("root", ["excess_air", "economizer", "condensate", "blowdown", "combined"])
def test_loss_classification_and_quantification(root):
    d, expected = case(root)
    intervals, findings, summary = analyze(d, CFG)
    expected_mmbtu = expected.sum() / 12 * 3800 * CFG["hhv_btu_scf"] / 1e6
    q = findings[findings.status == "quantified"]
    assert list(q.code) == [root]
    assert q.fuel_mmbtu.sum() == pytest.approx(expected_mmbtu, rel=0.15)
    assert summary["excess_fuel_mmbtu"] == pytest.approx(expected_mmbtu, rel=0.03)
    assert summary["cost"] == pytest.approx(summary["excess_fuel_mmbtu"] * 4)
    assert summary["co2_t"] == pytest.approx(summary["excess_fuel_mmbtu"] * 0.05306)
    assert summary["annual_fuel_mmbtu"] == pytest.approx(
        summary["excess_fuel_mmbtu"] * 6000 / summary["comparable_hours"]
    )
    assert intervals.efficiency_hhv_pct.dropna().between(60, 100).all()


def test_meter_bias_is_excluded_entirely():
    d, bad = case("meter_bias")
    intervals, findings, summary = analyze(d, CFG)
    assert not intervals.loc[bad, "included"].any()
    assert (findings.code == "meter_bias").any()
    assert not findings.fuel_mmbtu.notna().any()
    assert abs(summary["excess_fuel_mmbtu"]) < 0.2
    assert summary["annual_fuel_mmbtu"] is None


def test_normal_load_never_claims_savings():
    d, _ = case("normal")
    _, f, s = analyze(d, CFG)
    assert not f.fuel_mmbtu.notna().any()
    assert abs(s["excess_fuel_mmbtu"]) < s["uncertainty_fuel_mmbtu"]


def test_without_baseline_direct_efficiency_still_available():
    d, _ = case("normal")
    _, f, s = analyze(d.drop(columns="baseline"), CFG)
    assert s["efficiency_hhv_pct"] is not None
    assert s["excess_fuel_mmbtu"] is None
    assert f.fuel_mmbtu.notna().sum() == 0


def test_missing_hhv_leaves_only_standard_volume():
    d, _ = case()
    _, f, s = analyze(d, {"annual_hours": 6000})
    assert s["excess_gas_scf"] > 0
    assert s["efficiency_hhv_pct"] is None
    assert s["excess_fuel_mmbtu"] is None
    assert s["co2_t"] is None
    assert f.gas_scf.notna().any()


def test_unsupported_load_and_timestamp_gap_are_not_integrated():
    d, bad = case()
    d.loc[bad, "net_steam_klb_h"] *= 2
    d["timestamp"] = d["timestamp"] + pd.to_timedelta(60 * bad.astype(int), unit="h")
    intervals, f, s = analyze(d, CFG)
    assert not intervals.loc[intervals.net_steam_klb_h > 40, "included"].any()
    assert (intervals.exclusion_reason == "gap_or_final_sample").any()
    assert s["coverage_fraction"] < 0.75
    assert s["annual_fuel_mmbtu"] is None
    assert (f.code == "unsupported_load").any()


def test_pressure_basis_and_no_negative_residual_clipping():
    d, mask = case("normal")
    d.loc[mask, "gas_scfh"] *= 0.98
    _, _, s = analyze(d, CFG)
    assert s["excess_fuel_mmbtu"] < 0
    assert s["efficiency_hhv_pct"] > 60


def test_fields_and_config_validation():
    d, _ = case()
    with pytest.raises(ValueError, match="timestamp"):
        analyze(d.drop(columns="timestamp"), CFG)
    with pytest.raises(ValueError, match="annual_hours"):
        analyze(d, {**CFG, "annual_hours": 9000})


def test_report_headline_annual_and_evidence_escape():
    intervals = pd.DataFrame(
        {
            "timestamp": pd.date_range("2026-01-01", periods=4, freq="h", tz="UTC"),
            "observed_fuel_mmbtu_h": [20.0, 21.0, 21.0, 22.0],
            "expected_fuel_mmbtu_h": [19.0, 19.0, 19.0, 20.0],
            "steam_klb_h": [13.0, 15.0, 14.0, 15.0],
            "included": [True, True, False, True],
        }
    )
    findings = pd.DataFrame(
        [
            {
                "code": "economizer",
                "status": "quantified",
                "confidence": "medium",
                "evidence": "<iframe onload=x>",
                "cost": 400,
                "fuel_mmbtu": 100,
            }
        ]
    )
    result = render_html(
        intervals,
        findings,
        {
            "excess_fuel_mmbtu": 100,
            "cost": 400,
            "co2_t": 5.306,
            "coverage_fraction": 0.998,
            "first_timestamp": "2026-01-01T00:00:00Z",
            "last_timestamp": "2026-01-01T03:00:00Z",
            "annual_fuel_mmbtu": 3000,
            "annual_cost": 12000,
            "annual_co2_t": 159.18,
            "annual_hours": 6000,
        },
        {"currency": "USD"},
    )
    assert "Annual scenario" in result and "12,000" in result and "6,000 comparable" in result
    assert "99.8" in result and "2026-01-01T00:00:00Z" in result and ">400<" in result
    assert "<iframe" not in result and "&lt;iframe" in result
    assert "<svg" in result and "data-series=" in result
    assert "Reduced economizer heat recovery" in result


def test_report_does_not_invent_annualization():
    result = render_html(pd.DataFrame(), pd.DataFrame(), {}, {})
    assert "Annual scenario not estimated" in result
    assert "No opportunity was isolated" in result


def test_manager_first_with_rank_dates_actions_and_separate_meter_warning():
    rows = [
        dict(
            code="condensate",
            status="quantified",
            cost=200,
            fuel_mmbtu=50,
            start="2026-03-01T12:30:00Z",
            end="2026-03-02T09:15:00Z",
        ),
        dict(
            code="combined",
            status="quantified",
            cost=500,
            fuel_mmbtu=125,
            evidence="Evidence: excess_air, economizer.",
            start="2026-03-05T12:30:00Z",
            end="2026-03-05T19:30:00Z",
        ),
        dict(code="meter_bias", status="excluded", cost=100, fuel_mmbtu=25),
        dict(code="normal_load", status="normal"),
        dict(code="unsupported_load", status="excluded"),
    ]
    result = render_html(pd.DataFrame(), pd.DataFrame(rows), {}, {"currency": "USD"})
    before, appendix = result.split('<details class="appendix"', maxsplit=1)
    assert before.index("Annual scenario") < before.index("Issues to act on")
    assert before.index("Excess air and poor economizer recovery") < before.index(
        "Reduced hot condensate return"
    )
    assert all(
        label in before
        for label in (
            "Likely root cause",
            "Corrective action",
            "Mar 1 to Mar 2, 2026",
            "Mar 5, 2026, 12:30 to 19:30 UTC",
            "USD 500",
        )
    )
    issue_area, meter_area = before.split("Verify before counting savings")
    assert "Possible gas-meter bias" not in issue_area and "Possible gas-meter bias" in meter_area
    assert "Not estimated" in meter_area and "USD 100" not in meter_area
    assert "Normal load change" not in before and "Normal load change" in appendix
    assert "Full-period trends" not in before and "Full-period trends" in appendix
    assert all(f'id="evidence-{i}"' in appendix for i in (100, 101, 102))


def test_combined_issue_never_invents_mechanisms_without_evidence():
    rows = pd.DataFrame([dict(code="combined", status="quantified", fuel_mmbtu=500)])
    result = render_html(pd.DataFrame(), rows, {}, {})
    main = result.split('<details class="appendix"', maxsplit=1)[0]
    assert "Multiple losses at the same time" in main
    assert "Excess air and poor economizer recovery" not in main
    assert "500.0 MMBtu" in main


def test_long_export_respects_bad_quality_and_does_not_fill(tmp_path: Path):
    data = tmp_path / "input.csv"
    data.write_text(
        "timestamp,tag,value,quality\n"
        "2026-01-01T00:00:00Z,gas,20,good\n"
        "2026-01-01T00:00:30Z,gas,30,bad\n"
        "2026-01-01T00:02:00Z,gas,25,good\n"
    )
    df = read_input(
        data,
        {
            "tag_map": {"gas_scfh": {"source": "gas", "source_unit": "scf/h"}},
            "grid_minutes": 1,
            "good_quality": ["good"],
        },
    )
    assert df["gas_scfh"].isna().tolist() == [True, True, False]
    assert df["gas_scfh"].iloc[2] == 25


def test_wide_explicit_units_and_baseline(tmp_path: Path):
    data = tmp_path / "input.csv"
    data.write_text("timestamp,steam\n2026-01-01 00:00,41000\n2026-01-02 00:00,32000\n")
    mapping = {"steam_klb_h": {"source": "steam", "source_unit": "lb/h", "scale": 0.001}}
    with pytest.raises(ValueError, match="Timezone-naive"):
        read_input(data, {"tag_map": mapping})
    converted = read_input(
        data,
        {
            "tag_map": mapping,
            "input_timezone": "UTC",
            "baseline_utc": ["2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"],
        },
    )
    assert converted["steam_klb_h"].tolist() == [41, 32]
    assert converted["baseline"].tolist() == [1, 0]


def test_assumptions_not_filled_or_outside_range():
    assert _config(None, None, None, None) == {}
    with pytest.raises(ValueError, match="annual_hours"):
        _config(None, 30000, None, None)


def test_output_contract(tmp_path: Path):
    df = pd.DataFrame({"timestamp": pd.date_range("2026-01-01", periods=2, freq="h", tz="UTC")})
    write_outputs(tmp_path, df, pd.DataFrame(columns=["code"]), {}, {})
    assert {p.name for p in tmp_path.iterdir()} == {
        "boiler_audit.html",
        "findings.csv",
        "interval_results.csv",
        "run_record.toml",
    }


def test_wide_keeps_quality_and_steam_state(tmp_path: Path):
    p = tmp_path / "input.csv"
    p.write_text(
        "timestamp,steam_f,feedwater_psig,quality,data_quality_good\n"
        "2026-01-01T00:00:00Z,365,175,GOOD,False\n"
    )
    actual = read_input(p, {})
    assert actual.loc[0, "steam_f"] == 365 and actual.loc[0, "feedwater_psig"] == 175
    assert actual.loc[0, "quality"] == "GOOD" and not actual.loc[0, "data_quality_good"]
    explicit = read_input(p, {"quality_column": "quality", "good_quality": ["GOOD"]})
    assert explicit.loc[0, "quality"] and not explicit.loc[0, "data_quality_good"]


def test_terminal_summary_reports_both_periods():
    observed, annual = _headline_lines(
        {
            "excess_gas_scf": 10000,
            "excess_fuel_mmbtu": 10.2,
            "cost": 40.8,
            "co2_t": 0.54,
            "annual_hours": 2000,
            "annual_gas_scf": 50000,
            "annual_fuel_mmbtu": 51,
            "annual_cost": 204,
            "annual_co2_t": 2.7,
        },
        "USD",
    )
    assert (
        "10,000 scf" in observed
        and "41 USD" in observed
        and "0.5 metric tons direct CO₂" in observed
    )
    assert "2,000 comparable hours" in annual and "50,000 scf" in annual and "204 USD" in annual


def test_physical_balance_and_direction():
    hours = 2 * DAY
    drivers = _drivers(7, hours)
    events = _events(7, 2)
    dirty, closure = _physics(drivers, events)
    clean, _ = _physics(drivers, [e for e in events if e.code == "normal_load"])
    assert float(np.max(np.abs(closure))) < 1e-5
    np.testing.assert_allclose(
        dirty["feedwater_klb_h"], dirty["steam_klb_h"] + dirty["blowdown_klb_h"]
    )
    np.testing.assert_allclose(
        dirty["feedwater_klb_h"],
        dirty["makeup_klb_h"] + dirty["condensate_klb_h"] + dirty["deaerator_steam_klb_h"],
    )
    for e in events:
        i = (e.start + e.stop) // 2
        if e.code in {"normal_load", "meter_bias"}:
            assert dirty["gas_scfh"][i] == clean["gas_scfh"][i]
        else:
            assert dirty["gas_scfh"][i] > clean["gas_scfh"][i]
        if e.code == "excess_air":
            assert dirty["dry_o2_pct"][i] > clean["dry_o2_pct"][i]
        if e.code == "economizer":
            assert dirty["econ_water_out_f"][i] < clean["econ_water_out_f"][i]
            assert dirty["stack_f"][i] > clean["stack_f"][i]
        if e.code == "condensate":
            assert dirty["feedwater_f"][i] == clean["feedwater_f"][i]
            assert dirty["deaerator_steam_klb_h"][i] > clean["deaerator_steam_klb_h"][i]
        if e.code == "blowdown":
            assert dirty["blowdown_klb_h"][i] > clean["blowdown_klb_h"][i]


def test_generate_files_quality_and_separate_truth(tmp_path: Path):
    meta = generate(tmp_path, 7, 2)
    data = pd.read_csv(tmp_path / "historian.csv", parse_dates=["timestamp"])
    truth = pd.read_csv(tmp_path / "truth/events.csv", parse_dates=["start", "end"])
    assert list(data) == ["timestamp", "baseline", *TAGS]
    assert len(data) == 2 * 24 * 60
    assert data.loc[data["baseline"] == 1, "timestamp"].max() < truth["start"].min()
    assert data["steam_klb_h"].isna().any()
    assert set(truth["root"]) == {case[0] for case in CASES}
    assert (truth["end"] > truth["start"]).all()
    assert truth.loc[truth["root"].isin(["normal_load", "meter_bias"]), "fuel_mmbtu"].eq(0.0).all()
    assert truth.loc[~truth["root"].isin(["normal_load", "meter_bias"]), "fuel_mmbtu"].gt(0.0).all()
    combined = truth[truth["root"] == "combined"].iloc[0]
    assert combined["fuel_mmbtu"] == pytest.approx(
        combined["standalone_air_mmbtu"]
        + combined["standalone_economizer_mmbtu"]
        + combined["interaction_mmbtu"]
    )
    native = tmp_path / meta["irregular_export"]
    long = pd.read_csv(native)
    assert set(long.columns) == {"timestamp", "tag", "value", "quality"}
    assert set(long["quality"]) == {0, 2}
    assert long.groupby("tag").size().nunique() > 1
    assert not any("fault" in col for col in data.columns)
    assert (tmp_path / "PFD.svg").is_file()
    assert (tmp_path / "audit_config.toml").is_file()
    assert (tmp_path / "dataset.toml").is_file()


FINDINGS = pd.DataFrame(
    [
        {
            "code": "blowdown",
            "status": "quantified",
            "fuel_mmbtu": 100.0,
            "cost": 400.0,
            "annual_fuel_mmbtu": 3000.0,
            "annual_cost": 12000.0,
        },
        {"code": "excess_air", "status": "lead", "fuel_mmbtu": None, "cost": None},
        {"code": "meter_bias", "status": "excluded", "fuel_mmbtu": None, "cost": None},
    ]
)
REVIEW = {
    "source": "drawing 100-PID-001",
    "items": {
        "deaerator_vent_condenser": {"status": "not_shown"},
        "o2_trim": {"status": "not_shown", "evidence": "AT-301 <indicates only>"},
        "blowdown_heat_recovery": {"status": "not_shown"},
        "auto_blowdown": {"status": "not_shown"},
        "economizer": {"status": "present"},
        "fan_vfd": {"status": "unclear"},
    },
}


def test_validate_rejects_unknown_items_and_statuses():
    assert validate(None) is None
    with pytest.raises(ValueError, match="Unknown pid_review item"):
        validate({"items": {"solar_panels": {"status": "not_shown"}}})
    with pytest.raises(ValueError, match="needs a status"):
        validate({"items": {"o2_trim": {"status": "missing"}}})
    with pytest.raises(ValueError, match="additional"):
        validate({"items": {}, "additional": [{"why": "no title"}]})


def test_measured_losses_rank_first_and_unclear_is_not_recommended():
    result = recommendations(validate(REVIEW), FINDINGS)
    keys = [r["key"] for r in result["recommend"]]
    assert keys == [
        "blowdown_heat_recovery",
        "auto_blowdown",
        "o2_trim",
        "deaerator_vent_condenser",
    ]
    assert [r["priority"] for r in result["recommend"]] == [1, 2, 3, 4]
    assert result["recommend"][0]["audit_support"]["annual_cost"] == 12000.0
    assert result["recommend"][2]["audit_support"]["fuel_mmbtu"] is None
    assert result["recommend"][3]["audit_support"] is None
    assert [i["key"] for i in result["present"]] == ["economizer"]
    assert [i["key"] for i in result["unclear"]] == ["fan_vfd"]


def _html(capital):
    intervals = pd.DataFrame(
        {"timestamp": pd.date_range("2026-01-01", periods=3, freq="h", tz="UTC")}
    )
    return render_html(
        intervals, FINDINGS, {}, {"currency": "USD", "capital_improvements": capital}
    )


def test_report_lists_capital_after_issues_in_priority_order():
    html = _html(recommendations(REVIEW, FINDINGS))
    assert html.index("Issues to act on") < html.index("Capital improvements to consider")
    assert "<ol class='capital-list'>" in html and "In priority order" in html
    assert "Related blowdown loss: USD 12,000 a year." in html
    assert "same blowdown loss as item 1; do not add the two" in html
    assert "related excess air lead" in html
    assert "&lt;indicates only&gt;" in html and "<indicates only>" not in html
    assert "Could not tell from the drawings" in html and "Already on the drawings" in html


def test_report_without_review_says_no_drawings_were_reviewed():
    assert "No P&amp;IDs were reviewed" in _html(recommendations(None, FINDINGS))


def test_headline_dollars_and_annual_issue_impact():
    intervals = pd.DataFrame(
        {"timestamp": pd.date_range("2026-01-01", periods=3, freq="h", tz="UTC")}
    )
    findings = pd.DataFrame(
        [
            {
                "code": "excess_air",
                "status": "quantified",
                "cost": 213.0,
                "fuel_mmbtu": 50.7,
                "annual_cost": 7774.0,
                "annual_fuel_mmbtu": 1850.0,
                "root_cause": "O₂ averaged 5.2% against a normal 3.0% for this load.",
                "action": "Check AT-211 against a portable analyzer.",
            }
        ]
    )
    html = render_html(
        intervals,
        findings,
        {"cost": 325.0, "annual_cost": 11844.0, "annual_co2_t": 149.6},
        {"currency": "USD"},
    )
    assert "Excess fuel cost per year" in html and "<p class='hero-value'>USD 11,844</p>" in html
    assert "USD 325 in the observed period" in html and "149.6 metric tons" in html
    assert "Annual impact" in html and "USD 7,774 / yr" in html and "Period impact" not in html
    assert "O₂ averaged 5.2% against a normal 3.0%" in html and "Check AT-211" in html
    assert "Too much air may be carrying" not in html
    no_hours = render_html(
        intervals,
        findings.drop(columns=["annual_cost", "annual_fuel_mmbtu"]),
        {"cost": 325.0},
        {"currency": "USD"},
    )
    assert "Excess fuel cost in the observed period" in no_hours and "USD 213 in period" in no_hours


W_TAGS = {
    "dry_o2_pct": {"source": "AT-211", "source_unit": "percent dry"},
    "blowdown_klb_h": {"source": "FT-140", "source_unit": "klb/h"},
}


def test_excess_air_cites_readings_and_site_tag():
    root, action = describe(
        "excess_air",
        {
            "dry_o2_pct": {"actual": 5.21, "normal": 3.0},
            "stack_f": {"actual": 358.0, "normal": 330.0},
        },
        W_TAGS,
        "on Oct 6",
    )
    assert root.startswith(
        "O₂ averaged 5.2% against a normal 3.0% for this load, and the stack ran 28 °F hotter"
    )
    assert "AT-211" in action


def test_blowdown_meter_and_load_cases():
    root, action = describe(
        "blowdown",
        {"blowdown_fraction": {"actual": 0.10, "normal": 0.04}},
        W_TAGS,
        "between Oct 9 and Oct 10",
    )
    assert "Blowdown was 10.0% of steam flow against a normal 4.0%" in root
    assert "FT-140" in action and "between Oct 9 and Oct 10" in action
    root, _ = describe(
        "meter_bias",
        {"gas_scfh": {"actual": 109.3, "normal": None}, "reference_gas_scfh": {"actual": 100.0}},
        {},
        "",
    )
    assert root == "The boiler gas meter read 9.3% higher than the check meter."
    root, action = describe("normal_load", {"load_klb_h": {"actual": 27.1, "normal": 33.0}}, {}, "")
    assert "27.1 klb/h against 33.0 klb/h" in root and action.startswith("No action needed")
    load = {"actual": 18.2, "normal": 33.0, "low": 22.2, "high": 43.4}
    root, _ = describe("unsupported_load", {"load_klb_h": load}, {}, "")
    assert "outside the 22.2\u201343.4 klb/h" in root
    root, _ = describe("unsupported_load", {"load_klb_h": {**load, "actual": 30.0}}, {}, "")
    assert "steam pressure or ambient temperature was outside" in root


def test_combined_sentence_and_missing_data_fallback():
    root, _ = describe(
        "combined",
        {
            "dry_o2_pct": {"actual": 5.9, "normal": 3.0},
            "econ_recovery_mmbtu_h": {"actual": 1.21, "normal": 2.07},
            "stack_f": {"actual": 445, "normal": 330},
        },
        {},
        "",
    )
    assert root.startswith(
        "O₂ averaged 5.9% against a normal 3.0%, the economizer recovered 1.21 MMBtu/h"
    )
    assert "and the stack ran 115 °F hotter than normal." in root
    root, _ = describe("excess_air", {}, {}, "")
    assert root == "The available readings do not establish a cause."


def test_cli_simulate_and_audit_end_to_end(tmp_path: Path):
    from azoth.plant_data.cli import main as plant_main

    sim = tmp_path / "sim"
    out = tmp_path / "out"
    generate(sim, seed=7, days=2)
    assert (
        plant_main(
            [
                "boiler",
                str(sim / "historian.csv"),
                "--config",
                str(sim / "audit_config.toml"),
                "--out",
                str(out),
            ]
        )
        == 0
    )
    for name in ("boiler_audit.html", "findings.csv", "interval_results.csv", "run_record.toml"):
        assert (out / name).is_file()
    import tomllib

    record = tomllib.loads((out / "run_record.toml").read_text(encoding="utf-8"))
    assert record["input_name"] == "historian.csv"
    assert record["provenance"]["kind"] == "application-extension"
    assert record["provenance"]["registered_calculations"] == [
        "eos.water_phase",
        "eos.iapws_saturation_pressure",
    ]
