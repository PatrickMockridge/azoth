"""ISA-5.1 tag parsing, ported with pid-to-kg's cases so both tools read tags alike."""

import pytest

from azoth.pnid.design.isa import normalize_tag, parse_isa_tag


@pytest.mark.parametrize(
    "raw, expected",
    [
        ("FIT 0502", "FIT-0502"),
        ("fit-0502", "FIT-0502"),
        ("FIT0502", "FIT-0502"),
        ("FIT_0502", "FIT-0502"),
        ("660 TK 004", "660-TK-004"),
        ("P-101A", "P-101A"),
        ("LIC – 200", "LIC-200"),  # noqa: RUF001
        ("  ", None),
        (None, None),
    ],
)
def test_normalize_tag(raw, expected):
    assert normalize_tag(raw) == expected


@pytest.mark.parametrize(
    "tag, role, variable, loop",
    [
        ("FIT-0502", "transmitter", "flow", "F-0502"),
        ("FE-0502", "element", "flow", "F-0502"),
        ("FIC-101", "controller", "flow", "F-101"),
        ("FV-101", "final_element", "flow", "F-101"),
        ("FY-101", "relay", "flow", "F-101"),
        ("LSLL-201", "switch", "level", "L-201"),
        ("PDIT-300", "transmitter", "differential pressure", "P-300"),
        ("PSV-7", "relief_device", "pressure", "P-7"),
        ("LAH-1201", "alarm", "level", "L-1201"),
        ("HS-1201", "hand_switch", "hand", "H-1201"),
        ("ZSO-101", "switch", "position", "Z-101"),
    ],
)
def test_parse_isa(tag, role, variable, loop):
    p = parse_isa_tag(tag)
    assert p is not None
    assert (p.role, p.variable, p.loop_key) == (role, variable, loop)


@pytest.mark.parametrize("tag", ["P-101A", "E-201", "QQQ", "1001"])
def test_equipment_and_junk_are_not_instruments(tag):
    p = parse_isa_tag(tag)
    assert p is None or p.role != "transmitter"
