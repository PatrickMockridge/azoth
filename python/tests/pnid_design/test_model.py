import tomllib

import pytest
from _pidgen_fixtures import EXAMPLES
from pydantic import ValidationError

from azoth.pnid.design.model import PidModel, load, load_raw, to_toml


def test_example_validates():
    m = load(EXAMPLES / "tk101" / "model.toml")
    assert m.equipment[0].tag == "TK-101"
    assert m.lines[0].from_.startswith("bl:")


def test_unknown_fields_are_rejected():
    data = tomllib.loads((EXAMPLES / "tk101" / "model.toml").read_text(encoding="utf-8"))
    data["lines"][0]["colour"] = "blue"
    with pytest.raises(ValidationError):
        PidModel.model_validate(data)


def test_to_toml_uses_from_alias_and_round_trips(tmp_path):
    raw = load_raw(EXAMPLES / "tk101" / "model.toml")
    text = to_toml(raw)
    assert "from = " in text and "from_ =" not in text
    path = tmp_path / "roundtrip.toml"
    path.write_text(text, encoding="utf-8")
    assert load_raw(path).lines[0].from_ == raw.lines[0].from_
