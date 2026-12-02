"""Spec-driven tests for the ``eos.electrolyte_phase_boundary_pressure`` model."""

from __future__ import annotations

from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen
from azoth.core.errors import InvalidInputError
from azoth.eos import electrolyte_phase_boundary_pressure

MODEL_ID = "eos.electrolyte_phase_boundary_pressure"
SPEC = _models_gen.model(MODEL_ID)
CASES = SPEC["cases"]


def _pascals(value: Any) -> float:
    return float(value.to("Pa").magnitude) if hasattr(value, "to") else float(value)


def call(case: dict[str, Any]) -> Any:
    return electrolyte_phase_boundary_pressure(**h.model_kwargs(SPEC, case["inputs"]))


@pytest.mark.parametrize("case", CASES, ids=lambda c: c["id"])
def test_spec_case(case: dict[str, Any]) -> None:
    result = call(case)
    for name, expected in case["expected"].items():
        got = getattr(result, name)
        if name == "target_present_at_lower_bound":
            assert got == (expected != 0.0), f"{case['id']}: {name}"
        elif isinstance(expected, str):
            assert got == expected, f"{case['id']}: {name}"
        else:
            h.assert_close(_pascals(got), expected, case["tolerance"], f"{case['id']} ({name})")

    lower = _pascals(result.lower_bound)
    upper = _pascals(result.upper_bound)
    boundary = _pascals(result.boundary_value)
    assert lower < boundary < upper, f"{case['id']}: the answer is inside the bracket"
    assert _pascals(result.bracket_width) <= case["inputs"]["tolerance_pressure"]
    assert result.lower_topology != result.upper_topology
    assert (
        result.target_phase in result.lower_topology or result.target_phase in result.upper_topology
    )
    assert result.target_phase_fraction > 1.0e-10
    assert result.flash_evaluations == result.iterations + 2
    assert result.max_material_balance_residual <= 1.0e-7
    assert result.max_phase_normalization_residual <= 1.0e-10
    assert abs(float(result.aqueous_charge_molality.to("mol/kg").magnitude)) <= 1.0e-8
    assert result.max_ion_mole_fraction_outside_aqueous <= 1.0e-30
    assert result.max_log_fugacity_residual <= 1.0e-5


def test_an_unbracketed_or_reversed_bracket_is_refused() -> None:
    inputs = dict(CASES[0]["inputs"])
    # Both bounds above the 386.035 bara boundary: the gas is absent at both ends.
    # The reversed pair is the class's own constructor refusal.
    for lower, upper in ((390.0e5, 395.0e5), (400.0e5, 200.0e5)):
        refused = dict(inputs, lower_pressure=lower, upper_pressure=upper)
        with pytest.raises(InvalidInputError):
            electrolyte_phase_boundary_pressure(**h.model_kwargs(SPEC, refused))
