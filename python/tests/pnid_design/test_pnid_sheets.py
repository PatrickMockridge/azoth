"""Splitting a design into sheets and pairing its off-page connectors."""

import pytest
from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.model import load
from azoth.pnid.design.profile import Profile
from azoth.pnid.design.sheets import SheetError, split


def _views(name):
    model = load(EXAMPLES / name / "model.toml")
    return model, split(model)


def test_c201_splits_into_its_three_sheets_with_connector_pairs():
    _, views = _views("c201")
    assert [view.number for view in views] == ["P&ID-101", "P&ID-102", "P&ID-103"]
    connectors = [c for view in views for c in view.connectors]
    assert connectors
    by_key = {(c.id, c.kind, c.which): c for c in connectors}
    for connector in connectors:
        assert connector.number
        assert connector.partner_number
        partner = by_key[
            (connector.id, connector.kind, "from" if connector.which == "to" else "to")
        ]
        assert partner.sheet == connector.partner_sheet
        assert partner.number == connector.partner_number
        assert partner.partner_number == connector.number
        assert partner.partner_sheet == connector.sheet
    pairs = {(c.id, c.kind) for c in connectors}
    assert len(pairs) * 2 == len(connectors)
    assert {c.kind for c in connectors} == {"line", "signal"}


def test_a_line_that_crosses_sheets_is_split_at_sheet_break():
    model, views = _views("c201")
    profile = Profile.load(model.profile)
    crossing = next(
        line
        for line in model.lines
        if any(
            c.kind == "line" and c.id == line.seq and c.which == "to"
            for view in views
            for c in view.connectors
        )
    )
    outgoing = next(
        (view, c)
        for view in views
        for c in view.connectors
        if c.id == crossing.seq and c.which == "to"
    )
    incoming = next(
        (view, c)
        for view in views
        for c in view.connectors
        if c.id == crossing.seq and c.which == "from"
    )
    first_view, first_conn = outgoing
    second_view, second_conn = incoming
    first_line = next(ln for ln in first_view.model.lines if ln.seq == crossing.seq)
    second_line = next(ln for ln in second_view.model.lines if ln.seq == crossing.seq)
    assert first_line.to == f"offpage:{crossing.seq}"
    assert second_line.from_ == f"offpage:{crossing.seq}"
    assert first_conn.line_number == profile.line_number(crossing)
    assert second_conn.line_number == profile.line_number(crossing)
    assert len(first_line.items) + len(second_line.items) == len(crossing.items)
    assert first_view.number == first_conn.sheet
    assert second_view.number == second_conn.sheet


def test_cross_sheet_signals_get_pairs_and_remote_loops():
    _, views = _views("c201")
    connectors = [c for view in views for c in view.connectors]
    signals = [c for c in connectors if c.kind == "signal"]
    assert signals
    for c in signals:
        assert c.local
        assert c.partner_sheet != c.sheet
    # A sheet holding the far end of a split signal has a synthetic loop ending at SIG:...
    pseudo = [
        (view.number, loop.measurement, loop.controller)
        for view in views
        for loop in view.model.loops
        if loop.measurement.startswith("SIG:") or loop.controller.startswith("SIG:")
    ]
    assert pseudo


def test_b503_and_ct601_all_pairs_are_complete():
    for name in ("b503", "ct601"):
        _, views = _views(name)
        connectors = [c for view in views for c in view.connectors]
        by_key = {(c.id, c.kind, c.which): c for c in connectors}
        for connector in connectors:
            other = "from" if connector.which == "to" else "to"
            partner = by_key[(connector.id, connector.kind, other)]
            assert partner.number == connector.partner_number
        assert len(connectors) == 2 * len({(c.id, c.kind) for c in connectors})


def test_an_unknown_sheet_on_equipment_is_refused():
    model = load(EXAMPLES / "c201" / "model.toml")
    model.equipment[0].sheet = "P&ID-999"
    with pytest.raises(SheetError, match="not in sheets"):
        split(model)
