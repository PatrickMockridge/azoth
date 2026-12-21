"""Every model item maps to a symbol that exists in the library."""

import copy
import tomllib
import typing

import pytest
from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design.model import Instrument, Item, ItemKind, PidModel
from azoth.pnid.design.project import (
    EQUIPMENT_SYMBOLS,
    UPSTREAM_TO_NATIVE,
    _native_symbols,
)
from azoth.pnid.design.rules import run
from azoth.pnid.design.symbol_map import (
    BALLOONS,
    BY_KIND,
    BY_KIND_TYPE,
    CHECK_VALVES,
    NOT_A_SYMBOL,
    SHEET,
    VALVE_BODIES,
    UnmappedItem,
    all_symbol_ids,
    balloon_for,
    symbol_for,
)

NATIVE = _native_symbols()


def test_every_mapped_symbol_exists():
    item_symbols = all_symbol_ids() - set(BALLOONS.values()) - set(SHEET.values())
    assert item_symbols <= set(UPSTREAM_TO_NATIVE)
    assert set(UPSTREAM_TO_NATIVE.values()) <= set(NATIVE)


def test_every_item_kind_is_handled():
    kinds = set(typing.get_args(ItemKind))
    handled = (
        set(NOT_A_SYMBOL)
        | set(BY_KIND)
        | set(BY_KIND_TYPE)
        | {"valve", "control_valve", "check_valve"}
    )
    assert kinds == handled


@pytest.mark.parametrize(
    "kind, types",
    [
        ("valve", list(VALVE_BODIES)),
        ("check_valve", list(CHECK_VALVES)),
        *[(k, [t for t in tbl if t]) for k, tbl in BY_KIND_TYPE.items()],
    ],
)
def test_each_type_resolves(kind, types):
    for t in types:
        body, _act = symbol_for(Item(kind=kind, type=t))
        assert body in all_symbol_ids()


def test_control_valve_gets_an_actuator():
    body, act = symbol_for(Item(kind="control_valve", tag="FV-1", type="ball"))
    assert body == "valves/bodies/ball" and act == "valves/actuators/diaphragm"


def test_unknown_type_raises():
    with pytest.raises(UnmappedItem):
        symbol_for(Item(kind="valve", type="sluice"))


def test_balloons():
    assert balloon_for(Instrument(tag="LSHH-1", location="dcs", sis=True)) == BALLOONS["sis"]
    assert balloon_for(Instrument(tag="PI-1", location="field")) == "instruments/bubble-field"


def test_unknown_type_is_a_model_finding():
    d = tomllib.loads((EXAMPLES / "tk101" / "model.toml").read_text(encoding="utf-8"))
    d = copy.deepcopy(d)
    d["lines"][0]["items"][1]["type"] = "sluice"  # XV-103 on line 1001
    got = [f for f in run(PidModel.model_validate(d)) if f.rule == "MODEL"]
    assert any("sluice" in f.message for f in got)


def test_every_equipment_kind_has_a_default_symbol():
    from azoth.pnid.design.model import Equipment

    for kind in typing.get_args(Equipment.model_fields["kind"].annotation):
        assert kind in EQUIPMENT_SYMBOLS, kind
        assert EQUIPMENT_SYMBOLS[kind] in NATIVE, kind
