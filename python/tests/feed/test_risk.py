"""The risk register joins the worksheet, carries coverage and gates the headline."""

from __future__ import annotations

from azoth.feed.risk import build, validate

WORKSHEET = {
    "meta": {"case": "AZ-TEST"},
    "worksheet": [
        {
            "id": "HAZ-01",
            "risk": "high",
            "status": "Open - FEED",
            "consequence": "trip",
            "owner": "Process",
        },
        {"id": "HAZ-02", "risk": "medium", "status": "Closed", "consequence": "none"},
        {"id": "HAZ-03", "risk": "low", "status": "Open - FEED", "consequence": "small"},
    ],
}


def test_an_open_high_row_needs_a_disposition() -> None:
    register = build(WORKSHEET)
    ids = [row["id"] for row in register["risk"]]
    assert ids == ["HAZ-01"]
    row = register["risk"][0]
    assert row["coverage"] == "none"
    assert row["gate"] == "none"
    assert row["disposition_needed"] is True
    assert any("no disposition" in finding for finding in validate(register))


def test_an_authored_carried_row_closes_the_disposition() -> None:
    authored = [
        {
            "id": "HAZ-01",
            "source": "HAZ-01",
            "status": "carried",
            "coverage": "estimate-band",
            "affected": ["capex"],
            "gate": "auto",
            "owner": "Process",
            "closure": {"evidence": "the class-4 band covers the rework"},
        }
    ]
    register = build(WORKSHEET, authored)
    assert register["risk"][0]["coverage"] == "estimate-band"
    assert register["risk"][0]["gate"] == "none"
    assert validate(register) == []


def test_a_closed_row_needs_evidence() -> None:
    authored = [
        {
            "id": "HAZ-01",
            "status": "closed",
            "coverage": "estimate-band",
            "affected": [],
            "gate": "none",
        }
    ]
    register = build(WORKSHEET, authored)
    assert any("closure evidence" in finding for finding in validate(register))
