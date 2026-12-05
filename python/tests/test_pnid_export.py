"""The P&ID DEXPI export, opened by pyDEXPI.

The fixture is written by ``gen_ui_fixtures.py`` through ``azoth pnid export``,
so this reads the library's current output and not a hand-written sample.
pyDEXPI is a dev dependency; a missing one is a failure rather than a skip,
because a file this project claims to exchange has to load in the library the
DEXPI community reads it with.
"""

from __future__ import annotations

from pathlib import Path

from pydexpi.loaders import load_xml_file
from pydexpi.validation import validate

FIXTURE = Path(__file__).resolve().parents[2] / "ui" / "test" / "fixtures" / "pnid-dexpi.xml"


def test_the_export_loads_in_pydexpi() -> None:
    assert FIXTURE.exists(), f"{FIXTURE} is missing; run tools/gen_ui_fixtures.py"
    model = load_xml_file(FIXTURE)
    conceptual = model.conceptualModel
    assert conceptual is not None
    assert conceptual.notes, "the note survives the load"
    issues = list(validate(model))
    assert not issues, [issue.short_description for issue in issues]
