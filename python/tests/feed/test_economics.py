"""The AACE band, the coherent corners and the open-risk gate."""

from __future__ import annotations

import pytest

from azoth.feed.economics import ACCURACY, compute

BASE = {
    "estimate_class": 4,
    "capex_musd": 384.80,
    "opex_musd_per_year": 40.13,
    "production_per_year": 16000.0,
    "production_unit": "t H2",
    "discount_rate": 0.08,
    "life_years": 20,
    "opex_band": {"low": -0.15, "high": 0.20},
    "production_band": {"low": -0.05, "high": 0.05},
}


def test_class_four_is_minus_thirty_plus_fifty() -> None:
    result = compute(BASE)
    assert ACCURACY[4] == (-0.30, 0.50)
    assert result["capex"]["low"] == pytest.approx(384.80 * 0.70)
    assert result["capex"]["high"] == pytest.approx(384.80 * 1.50)
    assert result["levelised"]["central"] == pytest.approx(4957.67, rel=1e-4)
    assert result["levelised"]["low"] < result["levelised"]["central"]
    assert result["levelised"]["high"] > result["levelised"]["central"]
    assert result["headline_gate"]["status"] == "clear"


def test_a_risk_with_no_coverage_blocks_a_headline() -> None:
    risky = {
        "id": "BASE-01",
        "coverage": "none",
        "affected": ["capex", "levelised"],
        "gate": "blocks-headline",
    }
    result = compute(BASE, [risky])
    assert result["headline_gate"]["status"] == "blocked"
    assert result["headline_gate"]["blocking"] == ["BASE-01"]


def test_an_estimate_band_risk_is_carried_without_double_counting() -> None:
    covered = {"id": "PIPE-01", "coverage": "estimate-band", "affected": ["capex"]}
    result = compute(BASE, [covered])
    assert result["headline_gate"]["status"] == "clear"
    assert result["headline_gate"]["carried"] == ["PIPE-01"]
    assert result["risk"]["contingency_musd"] == 0.0


def test_a_contingency_risk_adds_its_expected_cost() -> None:
    risk = {
        "id": "MAT-01",
        "coverage": "contingency",
        "affected": ["capex"],
        "probability": 0.5,
        "cost_range": {"low": 0.0, "high": 10.0, "basis": "judgment", "source_kind": "judgment"},
    }
    result = compute(BASE, [risk])
    assert result["risk"]["contingency_musd"] == pytest.approx(2.5)
    assert result["risk"]["contingency_low_musd"] == pytest.approx(0.0)
    assert result["risk"]["contingency_high_musd"] == pytest.approx(5.0)
    assert result["headline_gate"]["status"] == "clear"
