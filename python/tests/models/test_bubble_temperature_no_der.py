"""Spec-driven tests for the ``eos.bubble_temperature_no_der`` model."""

from __future__ import annotations

from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen
from azoth.eos import bubble_temperature_no_der

MODEL_ID = "eos.bubble_temperature_no_der"
SPEC = _models_gen.model(MODEL_ID)
CASES = SPEC["cases"]


def call(case: dict[str, Any]) -> Any:
    return bubble_temperature_no_der(**h.model_kwargs(SPEC, case["inputs"]))


@pytest.mark.parametrize("case", CASES, ids=lambda c: c["id"])
def test_spec_case(case: dict[str, Any]) -> None:
    result = call(case)
    for name, expected in case["expected"].items():
        got = getattr(result, name)
        if hasattr(got, "to"):
            got = got.to("K").magnitude
        if name == "supercritical":
            assert result.supercritical == (expected != 0.0), f"{case['id']}: {name}"
        elif isinstance(expected, list):
            for index, (actual, want) in enumerate(zip(got, expected, strict=True)):
                h.assert_close(actual, want, case["tolerance"], f"{case['id']} ({name}[{index}])")
        else:
            h.assert_close(got, expected, case["tolerance"], f"{case['id']} ({name})")
