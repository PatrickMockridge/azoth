"""The four named term-15 exceptions are the source's coefficients in both systems."""

from __future__ import annotations

import pytest

from azoth.eos.reference._mixture_state import _cpa_statoil_named


def test_teg_keeps_its_linear_quadratic_and_cubic_coefficients() -> None:
    term = _cpa_statoil_named("TEG", 0.42)
    assert term.p0 == 0.903477158616734
    assert term.p1 == 1.514853438
    assert term.p2 == -1.86430399826


@pytest.mark.parametrize(
    ("name", "p1", "p2"),
    [
        ("waterG", -1.0606510837, 2.2071936510),
        ("MEG2", -1.0053180150, 1.2736063639),
        ("TEG2", 1.8649645470, -4.6720397496),
    ],
)
def test_the_other_names_keep_the_fitted_linear_coefficient(
    name: str, p1: float, p2: float
) -> None:
    term = _cpa_statoil_named(name, 0.42)
    assert term.p0 == 0.42
    assert term.p1 == p1
    assert term.p2 == p2


def test_an_ordinary_name_is_the_fitted_soave_form() -> None:
    term = _cpa_statoil_named("water", 0.42)
    assert term.p0 == 0.42
    assert term.p1 == 0.0
    assert term.p2 == 0.0
