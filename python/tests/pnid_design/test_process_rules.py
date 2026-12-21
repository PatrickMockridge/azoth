"""Process design rules: the depropanizer example is clean, and each seeded design error is
caught by its rule. Also the families and traits that decide which rules apply."""

import copy

import pytest
from _pidgen_fixtures import EXAMPLES

from azoth.pnid.design import elaborate as elab
from azoth.pnid.design import families
from azoth.pnid.design.model import PidModel, load
from azoth.pnid.design.profile import Profile
from azoth.pnid.design.rules import Context, checks, run  # noqa: F401  (registers the rules)

C201 = EXAMPLES / "c201" / "model.toml"
BASE = load(C201).model_dump(by_alias=True, exclude_none=True)


def seeded(mutate):
    d = copy.deepcopy(BASE)
    mutate(d)
    return PidModel.model_validate(d)


def found(m, rule, where=None):
    return [f for f in run(m) if f.rule == rule and (where is None or where in f.where)]


def eq(d, tag):
    return next(e for e in d["equipment"] if e["tag"] == tag)


def line(d, seq):
    return next(ln for ln in d["lines"] if ln["seq"] == seq)


def test_example_has_no_process_findings():
    m = PidModel.model_validate(BASE)
    assert [str(f) for f in run(m) if f.rule.startswith(("SYS-", "TR-", "COL-"))] == []


# ------------------------------------------------------------ families and traits


def test_every_kind_has_a_family():
    from typing import get_args

    from azoth.pnid.design.model import Equipment

    kinds = set(get_args(Equipment.model_fields["kind"].annotation))
    missing = {k for k in kinds if k not in families.FAMILY_OF_KIND} - {"heater", "other"}
    assert missing == set()


def test_traits_come_from_kind_model_and_override():
    m = PidModel.model_validate(BASE)
    ctx = Context(m, Profile.load(m.profile))
    v202 = next(e for e in m.equipment if e.tag == "V-202")
    t = families.traits(ctx, v202)
    assert {"liquid-inventory", "gas-space", "feeds-pump", "hazardous", "light-ends"} <= t
    e203 = next(e for e in m.equipment if e.tag == "E-203")
    assert {"heat-input", "liquid-inventory", "two-fluids"} <= families.traits(ctx, e203)
    v202.traits = ["-light-ends"]
    assert "light-ends" not in families.traits(ctx, v202)


def test_unknown_trait_is_flagged():
    m = seeded(lambda d: eq(d, "V-202").update(traits=["levitating"]))
    assert found(m, "SYS-07", "V-202")


# ------------------------------------------------------------ system rules


def test_floating_level_needs_a_basis():
    def drop_basis(d):
        c = eq(d, "C-201")
        c["basis"] = [b for b in c.get("basis", []) if b.get("rule") != "SYS-01"]

    assert found(seeded(drop_basis), "SYS-01", "C-201")


def test_pressure_system_needs_a_pressure_loop():
    def drop_pic(d):
        d["loops"] = [lp for lp in d["loops"] if lp["id"] != "P-201"]
        # A basis waives the rule for its item as a whole: C-201's floating-sump basis would also
        # hide this. Known limitation; drop it so the pressure case is what is tested.
        eq(d, "C-201")["basis"] = []

    fs = found(seeded(drop_pic), "SYS-01")
    assert any("pressure" in f.message for f in fs)


def test_product_needs_a_sample_point():
    def drop_sample(d):
        ln = line(d, "2040")
        ln["items"] = [it for it in ln["items"] if it.get("role") != "sample"]

    assert found(seeded(drop_sample), "SYS-06", "2040")


def test_interlock_must_be_complete():
    def no_effects(d):
        next(il for il in d["interlocks"] if il["id"] == "I-203")["effects"] = []

    assert found(seeded(no_effects), "SYS-05")


# ------------------------------------------------------------ trait rules


def test_pump_low_low_trip_must_stop_every_pump():
    def one_pump(d):
        next(il for il in d["interlocks"] if il["id"] == "I-201")["effects"] = ["P-202A"]

    assert found(seeded(one_pump), "TR-02", "V-202")

    def no_trip(d):
        d["interlocks"] = [il for il in d["interlocks"] if il["id"] != "I-202"]

    assert found(seeded(no_trip), "TR-02", "E-203")


def test_heat_input_must_be_controlled_from_the_process():
    def fixed_steam(d):
        lp = next(lp for lp in d["loops"] if lp["id"] == "F-203")
        lp.pop("master", None)
        lp["kind"] = "simple"

    assert found(seeded(fixed_steam), "TR-04", "E-203")


def test_tube_rupture_needs_both_pressures_and_low_side_relief():
    assert found(seeded(lambda d: eq(d, "E-201").pop("design_p2_barg")), "TR-07", "E-201")

    def no_cw_relief(d):
        d["lines"] = [ln for ln in d["lines"] if ln["seq"] != "4003"]

    m = seeded(no_cw_relief)
    assert found(m, "TR-07", "E-201") and found(m, "TR-08", "E-201")

    # Within the 10/13 rule the low side needs no tube rupture relief.
    def close_pressures(d):
        eq(d, "E-201")["design_p2_barg"] = 16
        d["lines"] = [ln for ln in d["lines"] if ln["seq"] != "4003"]

    assert not found(seeded(close_pressures), "TR-07", "E-201")


def test_light_ends_drains_need_two_valves():
    def single(d):
        for ln in d["lines"]:
            for it in ln.get("items", []):
                if it.get("role") == "drain":
                    it.pop("double", None)

    m = seeded(single)
    assert found(m, "TR-13")
    changes, left = elab.elaborate(m)
    assert "TR-13" in {c.rule for c in changes}
    assert not [f for f in left if f.rule == "TR-13"]


def test_templates_double_light_ends_drains():
    m = PidModel.model_validate(BASE)
    drains = [
        it
        for ln in m.lines
        for it in ln.items
        if it.kind == "valve"
        and it.role == "drain"
        and it.origin
        and "light-ends" in m_fluid(m, ln).hazards
    ]
    assert drains and all(it.double for it in drains)


def m_fluid(m, ln):
    return next(f for f in m.fluids if f.id == ln.fluid)


@pytest.mark.parametrize("rule", ["COL-02", "COL-03", "COL-04"])
def test_column_rules_catch_missing_detail(rule):
    def strip(d):
        c = eq(d, "C-201")
        if rule == "COL-02":
            for n in c["nozzles"]:
                n.pop("tray", None)
        else:
            gone = {"COL-03": ("N7",), "COL-04": ("N3", "N8")}[rule]
            c["nozzles"] = [n for n in c["nozzles"] if n["id"] not in gone]
            tags = {"COL-03": {"PDT-205"}, "COL-04": {"TT-203", "TT-207"}}[rule]
            d["loops"] = [lp for lp in d["loops"] if lp["measurement"] not in tags]
            d["instruments"] = [i for i in d["instruments"] if i["tag"] not in tags]

    assert found(seeded(strip), rule, "C-201")


# ------------------------------------------- TR-21 fired equipment, cross-limited air/fuel

B503 = load(EXAMPLES / "b503" / "model.toml").model_dump(by_alias=True, exclude_none=True)


def _b503(mutate):
    d = copy.deepcopy(B503)
    mutate(d)
    return PidModel.model_validate(d)


def test_boiler_with_cross_limited_air_and_fuel_is_clean():
    assert found(_b503(lambda _d: None), "TR-21") == []


def test_o2_trim_setting_air_flow_directly_is_caught():
    # The defect that once shipped: no selectors, and AIC-541 setting FIC-540 on its own.
    def strip(d):
        d["loops"] = [lp for lp in d["loops"] if lp["id"] not in ("Y-540", "Y-542")]
        for lp in d["loops"]:
            if lp["id"] == "A-541":
                lp["final"] = ["FIC-540"]
            if lp["id"] in ("F-540", "F-542"):
                lp.pop("master", None)
        d["instruments"] = [i for i in d["instruments"] if i["tag"] not in ("FY-540", "FY-542")]

    msgs = [f.message for f in found(_b503(strip), "TR-21")]
    assert any("FIC-542" in m and "selector" in m for m in msgs), msgs
    assert any("FIC-540" in m and "selector" in m for m in msgs), msgs
    assert any("AIC-541" in m and "directly" in m for m in msgs), msgs
