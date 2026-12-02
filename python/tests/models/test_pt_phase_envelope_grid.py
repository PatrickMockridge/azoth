"""Spec-driven tests for the ``eos.pt_phase_envelope_grid`` model."""

from __future__ import annotations

from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen
from azoth.eos import pt_phase_envelope_grid

MODEL_ID = "eos.pt_phase_envelope_grid"
SPEC = _models_gen.model(MODEL_ID)
CASES = SPEC["cases"]


def call(case: dict[str, Any]) -> Any:
    return pt_phase_envelope_grid(**h.model_kwargs(SPEC, case["inputs"]))


@pytest.mark.parametrize("case", CASES, ids=lambda c: c["id"])
def test_spec_case(case: dict[str, Any]) -> None:
    result = call(case)
    for name, expected in case["expected"].items():
        got = getattr(result, name)
        unit = "K" if "temperature" in name else "Pa"
        h.assert_close(
            got.to(unit).magnitude, expected, case["tolerance"], f"{case['id']} ({name})"
        )
    assert len(result.boundary_pressure) == len(result.boundary_temperature)
    assert len(result.boundary_pressure) == len(result.boundary_vapour_fraction)
    assert result.flash_evaluations > 0
