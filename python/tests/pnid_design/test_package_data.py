"""The design package's data is resolvable and configured into the wheel."""

import tomllib

from _pidgen_fixtures import ROOT

from azoth.pnid.design import data


def test_rulebook_profile_and_examples_resolve():
    assert data.path("profiles/isa-ansi-d.toml").is_file()
    assert data.path("practices/index.toml").is_file()
    assert data.path("native_symbols.toml").is_file()
    assert data.path("examples/tk101/model.toml").is_file()
    assert data.path("dexpi/2.0.1/DEXPI_XML_Schema.xsd").is_file()


def test_the_wheel_include_covers_the_design_data():
    pyproject = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
    include = pyproject["tool"]["maturin"]["include"]
    assert "databank/pidgen/**/*" in include
