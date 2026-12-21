"""Templates expand into the arrangements the practice rules ask for, and elaborate fills gaps."""

import re

import pytest
from _pidgen_fixtures import EXAMPLES, REFERENCES

from azoth.pnid.design import elaborate as elab
from azoth.pnid.design.model import Item, PidModel, Use, load, load_raw
from azoth.pnid.design.rules import run
from azoth.pnid.design.templates import TEMPLATES, TemplateError, expand

TK101 = EXAMPLES / "tk101" / "model.toml"

FLUIDS = [
    {"id": "HC", "name": "Hydrocarbon", "phase": "liquid", "hazards": ["flammable"]},
    {"id": "CW", "name": "Cooling water", "phase": "liquid", "utility": True},
    {"id": "W", "name": "Process water", "phase": "liquid"},
    {"id": "N2", "name": "Nitrogen", "phase": "gas", "hazards": ["asphyxiant"], "utility": True},
    {"id": "LPS", "name": "LP steam", "phase": "steam", "hazards": ["hot"], "utility": True},
    {"id": "SC", "name": "Condensate", "phase": "condensate", "hazards": ["hot"], "utility": True},
]


def vessel(tag="V-1", contents="HC", **kw):
    return {
        "tag": tag,
        "kind": "vessel",
        "name": "Drum",
        "contents": contents,
        "relief": "none: test",
        "nozzles": [
            {"id": "N1", "size": 3},
            {"id": "N2", "size": 3},
            {"id": "N3", "size": 1},
            {
                "id": "V",
                "service": "vent",
                "size": 1,
                "items": [{"kind": "valve", "type": "ball", "role": "vent", "end": "blind"}],
            },
            {
                "id": "D",
                "service": "drain",
                "size": 2,
                "items": [{"kind": "valve", "type": "ball", "role": "drain", "end": "blind"}],
            },
        ],
        **kw,
    }


def model(lines=(), equipment=None, assemblies=(), instruments=()):
    return PidModel.model_validate(
        {
            "project": "t",
            "title": "t",
            "fluids": FLUIDS,
            "equipment": equipment if equipment is not None else [vessel()],
            "lines": list(lines),
            "assemblies": list(assemblies),
            "instruments": list(instruments),
        }
    )


def line(
    items, seq="100", size=3, fluid="HC", frm="bl:Feed", to="V-1:N1", service="P", spec="A1A", **kw
):
    return {
        "seq": seq,
        "size": size,
        "service": service,
        "spec": spec,
        "fluid": fluid,
        "from": frm,
        "to": to,
        "items": items,
        **kw,
    }


def sig(items):
    out = []
    for it in items:
        s = it.kind
        if it.role and it.role != "block":
            s = f"{it.role}"
        elif it.kind == "valve":
            s = "block"
        out.append(s)
    return out


def rules_in(m, ids):
    return [f for f in run(m) if f.rule in ids]


# ------------------------------------------------------------ cv_station


def test_cv_station_full():
    m = expand(model([line([{"use": "cv_station", "tag": "FV-1", "fail": "FC", "size": 2}])]))
    main = m.lines[0]
    assert sig(main.items) == [
        "tee",
        "block",
        "bleed",
        "reducer",
        "control_valve",
        "reducer",
        "bleed",
        "block",
        "tee",
    ]
    byp = m.lines[1]
    assert byp.from_ == f"tee:{main.items[0].id}" and byp.to == f"tee:{main.items[-1].id}"
    assert [(i.type, i.role, i.position) for i in byp.items] == [("globe", "bypass", "NC")]
    assert all(i.origin == "cv_station:FV-1" for i in main.items)
    assert rules_in(m, {"CV-01", "CV-02", "CV-03", "VLV-01", "VLV-02", "LIN-05"}) == []


def test_cv_station_non_hazardous_has_no_downstream_bleed():
    m = expand(model([line([{"use": "cv_station", "tag": "FV-1", "fail": "FO"}], fluid="W")]))
    assert sig(m.lines[0].items) == ["tee", "block", "bleed", "control_valve", "block", "tee"]


@pytest.mark.parametrize("opts", [{"sis": True}, {"size": 8}])
def test_cv_station_blocks_only_for_sis_or_large(opts):
    m = expand(model([line([{"use": "cv_station", "tag": "XV-1", "fail": "FC", **opts}], size=8)]))
    assert len(m.lines) == 1, "no bypass"
    assert "tee" not in sig(m.lines[0].items)
    assert rules_in(m, {"CV-02", "CV-04"}) == []


def test_cv_station_none_records_basis():
    m = expand(model([line([{"use": "cv_station", "tag": "FV-1", "fail": "FC", "style": "none"}])]))
    cv = m.lines[0].items[0]
    assert cv.kind == "control_valve" and any(b.rule == "CV-02" for b in cv.basis)
    assert rules_in(m, {"CV-02"}) == []


# ------------------------------------------------------------ line templates


def test_battery_limit_puts_the_block_at_the_limit():
    m = expand(
        model(
            [
                line(
                    [{"kind": "valve", "type": "gate"}, {"use": "battery_limit"}],
                    to="bl:Out",
                    frm="V-1:N2",
                ),
                line([{"use": "battery_limit"}], seq="101"),
            ]
        )
    )
    out, inn = m.lines
    assert sig(out.items[1:]) == ["blind", "bleed", "block"]  # unit side first, block at the limit
    assert sig(inn.items) == ["block", "bleed", "blind"]
    assert rules_in(m, {"ISO-04"}) == []


def test_utility_connection_double_blocks_into_hazardous_process():
    m = expand(
        model(
            [
                line(
                    [{"use": "utility_connection"}],
                    fluid="N2",
                    frm="utility:N2",
                    to="V-1:N3",
                    service="N",
                    spec="G1A",
                    size=1,
                )
            ]
        )
    )
    assert sig(m.lines[0].items) == ["block", "bleed", "block", "check_valve"]
    assert rules_in(m, {"UTL-01", "UTL-02"}) == []
    plain = expand(
        model(
            [
                line(
                    [{"use": "utility_connection"}],
                    fluid="N2",
                    frm="utility:N2",
                    to="V-1:N3",
                    service="N",
                    spec="G1A",
                    size=1,
                )
            ],
            equipment=[vessel(contents="W")],
        )
    )
    assert sig(plain.lines[0].items) == ["block", "check_valve"]


def test_psv_station_with_rupture_disc_and_telltale():
    m = expand(
        model(
            [
                line(
                    [
                        {
                            "use": "psv_station",
                            "tag": "PSV-7",
                            "rupture_disc": "RD-7",
                            "outlet_size": 4,
                        }
                    ],
                    frm="V-1:N2",
                    to="utility:Flare",
                    service="FL",
                    size=3,
                )
            ]
        )
    )
    assert sig(m.lines[0].items) == ["block", "rupture_disc", "tap", "psv", "reducer", "block"]
    assert {i.tag for i in m.instruments} == {"PI-7"}
    assert all(i.position == "CSO" for i in m.lines[0].items if i.kind == "valve")
    assert rules_in(m, {"REL-02", "REL-05", "INS-03"}) == []


def test_psv_to_atmosphere_has_no_outlet_block():
    m = expand(
        model(
            [
                line(
                    [{"use": "psv_station", "tag": "PSV-7"}],
                    fluid="W",
                    frm="V-1:N2",
                    to="open:Atmosphere, safe location",
                    service="VT",
                    size=2,
                )
            ],
            equipment=[vessel(contents="W")],
        )
    )
    assert sig(m.lines[0].items) == ["block", "psv"]


def test_orifice_run_adds_transmitter_and_note():
    m = expand(
        model([line([{"kind": "valve", "type": "gate"}, {"use": "orifice_run", "fe": "FE-9"}])])
    )
    assert [(i.kind, i.tag) for i in m.lines[0].items[1:]] == [
        ("flow_element", "FE-9"),
        ("tap", "FT-9"),
    ]
    assert any("FE-9" in n for n in m.lines[0].notes)
    assert [i.tag for i in m.instruments] == ["FT-9"]


def test_trap_station_with_bypass():
    m = expand(
        model(
            [
                line(
                    [{"use": "trap_station", "bypass": True}],
                    fluid="SC",
                    frm="V-1:N3",
                    to="utility:Condensate return",
                    service="SC",
                    spec="S1A",
                    size=1,
                )
            ]
        )
    )
    assert sig(m.lines[0].items) == [
        "tee",
        "block",
        "strainer",
        "steam_trap",
        "test",
        "check_valve",
        "block",
        "tee",
    ]
    assert m.lines[1].items[0].type == "globe" and m.lines[1].items[0].position == "NC"
    assert rules_in(m, {"STM-02", "STM-03", "VLV-02"}) == []


def test_dbb_and_sample_point():
    m = expand(model([line([{"use": "dbb", "blind": "spectacle"}, {"use": "sample_point"}])]))
    assert sig(m.lines[0].items) == ["block", "bleed", "block", "blind", "sample"]
    assert m.lines[0].items[-1].note == "closed-loop sample"


# ------------------------------------------------------------ assemblies

PUMPS = {
    "use": "pump_set",
    "tags": ["P-1A", "P-1B"],
    "name": "Pump",
    "contents": "HC",
    "min_flow_risk": True,
    "from": "V-1:N2",
    "to": "bl:Out",
    "suction_nozzle": 2,
    "discharge_nozzle": 1.5,
    "suction": {"seq": "200", "size": 3, "service": "P", "spec": "A1A"},
    "discharge": {
        "seq": "201",
        "size": 2,
        "service": "P",
        "spec": "A1A",
        "items": [{"use": "battery_limit"}],
    },
    "min_flow": {"to": "V-1:N3", "ro": "RO-1"},
}


def test_pump_set_is_complete():
    m = expand(model(assemblies=[PUMPS]))
    assert [e.tag for e in m.equipment] == ["V-1", "P-1A", "P-1B"]
    assert {i.tag for i in m.instruments} == {"PI-1A", "PI-1B"}
    seqs = [ln.seq for ln in m.lines]
    assert {"200", "201"} <= set(seqs) and len(
        seqs
    ) == 5  # suction, discharge, two branches, recycle
    # The template owns the piping; the process design of the drum it pumps from (level
    # control, low-low trip, sampling) is the model's, and the fixture leaves it out.
    process = ("SYS-", "TR-", "COL-", "VSL-", "HX-")
    assert [f for f in run(m) if not f.rule.startswith(process)] == []


def test_pd_pump_set_needs_relief():
    pd = {**PUMPS, "kind": "pump-pd"}
    with pytest.raises(TemplateError, match="relief"):
        expand(model(assemblies=[pd]))
    pd["relief"] = {"to": "V-1:N1"}
    del pd["min_flow"]
    m = expand(model(assemblies=[pd]))
    assert rules_in(m, {"PMP-04"}) == []
    assert sum(1 for ln in m.lines for it in ln.items if it.kind == "psv") == 2


def test_vessel_basics_adds_only_what_is_missing():
    bare = vessel()
    bare["nozzles"] = bare["nozzles"][:3]
    m = expand(
        model(
            equipment=[bare],
            assemblies=[{"use": "vessel_basics", "equipment": "V-1", "manway": True}],
        )
    )
    svc = {n.service for n in m.equipment[0].nozzles}
    assert {"vent", "drain", "manway"} <= svc
    assert rules_in(m, {"VD-01", "VD-03"}) == []
    again = expand(model(assemblies=[{"use": "vessel_basics", "equipment": "V-1"}]))
    assert len(again.equipment[0].nozzles) == 5


def test_level_bridle():
    m = expand(
        model(
            assemblies=[
                {
                    "use": "level_bridle",
                    "equipment": "V-1",
                    "top": "L1",
                    "bottom": "L2",
                    "lg": "LG-1",
                    "lt": "LT-1",
                    "switches": ["LSHH-1"],
                }
            ],
            instruments=[{"tag": "LT-1", "location": "field"}],
        )
    )
    br = m.lines[0]
    assert br.from_ == "V-1:L2" and br.to == "V-1:L1"
    assert [i.tag for i in br.items if i.kind == "tap"] == ["LT-1", "LG-1", "LSHH-1"]
    assert {i.tag for i in m.instruments} == {"LT-1", "LG-1", "LSHH-1"}
    assert rules_in(m, {"INS-03", "VD-03", "LIN-02", "MODEL"}) == []


def test_utility_station():
    m = expand(
        model(
            assemblies=[
                {
                    "use": "utility_station",
                    "tag": "US-1",
                    "hoses": [
                        {"service": "N", "fluid": "N2", "spec": "G1A"},
                        {"service": "LS", "fluid": "LPS", "spec": "S1A"},
                    ],
                }
            ]
        )
    )
    n2, steam = m.lines
    assert sig(n2.items) == ["block", "check_valve", "hose_connection"]
    assert steam.items[0].type == "globe"


# ------------------------------------------------------------ expansion


def test_unknown_template_and_bad_option():
    with pytest.raises(TemplateError, match="no template 'nope'"):
        expand(model([line([{"use": "nope"}])]))
    with pytest.raises(TemplateError, match="colour"):
        expand(model([line([{"use": "cv_station", "tag": "FV-1", "fail": "FC", "colour": "red"}])]))
    with pytest.raises(TemplateError, match="assembly"):
        expand(model([line([{"use": "pump_set"}])]))


def test_written_items_survive_expansion_as_the_same_objects():
    raw = load_raw(TK101)
    exp = expand(raw)
    written = raw.lines[0].items[1]
    assert isinstance(written, Item)
    assert any(it is written for ln in exp.lines for it in ln.items)
    assert any(isinstance(it, Use) for it in raw.lines[0].items), "raw model is untouched"


def test_every_template_is_documented():
    doc = (REFERENCES / "templates.md").read_text(encoding="utf-8")
    documented = set(re.findall(r"^### `(\w+)`", doc, re.M))
    assert documented == set(TEMPLATES)


# ------------------------------------------------------------ elaborate


def _stripped():
    d = load(TK101).model_dump(by_alias=True, exclude_none=True)
    L = {ln["seq"]: ln for ln in d["lines"]}
    for ln in d["lines"]:
        for it in ln["items"]:
            it.pop("origin", None)
    for e in d["equipment"]:
        e.pop("origin", None)
    d["lines"] = [{**ln, "origin": None} for ln in d["lines"]]
    L = {ln["seq"]: ln for ln in d["lines"]}
    L["1004"]["items"] = [i for i in L["1004"]["items"] if i["kind"] != "tap"]
    L["1003"]["items"] = [i for i in L["1003"]["items"] if i["kind"] != "strainer"]
    next(i for i in L["1003"]["items"] if i["kind"] == "reducer")["type"] = "concentric"
    L["1009"]["items"][0].pop("position")
    tk = d["equipment"][0]
    tk["nozzles"] = [n for n in tk["nozzles"] if n.get("service") != "drain"]
    for n in tk["nozzles"]:
        for it in n.get("items", []):
            it.pop("root", None)
    L["1001"]["items"] = [i for i in L["1001"]["items"] if i["kind"] != "blind"]
    d["instruments"] = [i for i in d["instruments"] if i["tag"] != "PI-104A"]
    return PidModel.model_validate(d)


def test_elaborate_fixes_the_mechanical_gaps():
    m = _stripped()
    before = {f.rule for f in run(m)}
    assert {"PMP-03", "PMP-06", "PMP-07", "REL-02", "VD-01", "INS-03", "ISO-04"} <= before
    changes, left = elab.elaborate(m)
    assert left == []
    assert {c.rule for c in changes} == {
        "PMP-03",
        "PMP-06",
        "PMP-07",
        "REL-02",
        "VD-01",
        "INS-03",
        "ISO-04",
    }
    from azoth.pnid.design.check_model import basis_register

    reg = basis_register(m)
    assert sum("elaborate" in why for _, _, why in reg) >= len(changes)


def test_elaborate_leaves_judgment_alone():
    m = _stripped()
    cv = next(it for ln in m.lines for it in ln.items if getattr(it, "tag", None) == "LV-101")
    cv.fail = None
    _, left = elab.elaborate(m)
    assert [f.rule for f in left] == ["CV-01"]


def test_elaborate_does_not_touch_template_output():
    m = load_raw(TK101)
    changes, left = elab.elaborate(m)
    assert changes == [] and left == []
