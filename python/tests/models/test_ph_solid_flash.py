"""`eos.ph_solid_flash`: the PH solid flash against the capture."""

from __future__ import annotations

import inspect

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import ph_solid_flash

Q = ureg.Quantity
MODEL_ID = "eos.ph_solid_flash"
SPEC = _models_gen.model(MODEL_ID)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(ph_solid_flash).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_captured_states(backend: str) -> None:
    for case in SPEC["cases"]:
        with use_backend(backend):  # type: ignore[arg-type]
            result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
        tolerance = float(case["tolerance"])
        assert result.temperature.to("K").magnitude == pytest.approx(
            case["expected"]["temperature"], rel=tolerance
        )
        assert result.solid_fraction == pytest.approx(
            case["expected"]["solid_fraction"], rel=tolerance
        )
        assert result.solid_fugacity_coefficient == pytest.approx(
            case["expected"]["solid_fugacity_coefficient"], rel=tolerance
        )
        assert result.phase_count == int(case["expected"]["phase_count"])
        assert sum(result.phase_fractions) == pytest.approx(1.0, rel=1.0e-6)


def test_a_solid_the_feed_does_not_carry_is_refused() -> None:
    with pytest.raises(InvalidInputError):
        ph_solid_flash(
            ["methane", "CO2"],
            [0.5, 0.5],
            Q(18.34e5, "Pa"),
            Q(-7637.0, "J/mol"),
            Q(208.2, "K"),
            "nitrogen",
            "pr",
        )
