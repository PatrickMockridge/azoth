"""`eos.amine_alkaline_reserve`: the reserve values and absences the capture pins."""

from __future__ import annotations

import inspect
from pathlib import Path
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.warnings import WarningCode
from azoth.eos import amine_alkaline_reserve

MODEL_ID = "eos.amine_alkaline_reserve"
SPEC = _models_gen.model(MODEL_ID)
CAPTURE = (
    Path(__file__).resolve().parents[3]
    / "validation"
    / "neqsim"
    / "captures"
    / "amine_buffered_ph_probe.tsv"
)


def _parse_capture() -> dict[str, dict[str, str]]:
    blocks: dict[str, dict[str, str]] = {}
    current: dict[str, str] | None = None
    for line in CAPTURE.read_text(encoding="utf-8").splitlines():
        if not line:
            continue
        if line.startswith("=== "):
            kind, _, name = line[4:].partition("=")
            current = blocks.setdefault(f"{kind}:{name}", {})
            continue
        assert current is not None, line
        key, *rest = line.split("\t")
        current[key] = rest[0] if rest else ""
    return blocks


BLOCKS = _parse_capture()


def _block(case: dict[str, Any]) -> dict[str, str]:
    scenario = str(case["source"]).rsplit(", ", 1)[1]
    return BLOCKS[f"scenario:{scenario}"]


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def _close(actual: float, expected: float, context: str) -> None:
    assert actual == pytest.approx(expected, rel=1e-12, abs=0.0), context


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_case_inputs_are_the_capture_state(backend: str) -> None:
    for case in SPEC["cases"]:
        block = _block(case)
        inputs = case["inputs"]
        assert inputs["measured_ph"] == pytest.approx(float(block["input.measured_ph"])), case["id"]
        assert inputs["measurement_temperature"] == pytest.approx(
            float(block["input.measurement_temperature_k"])
        ), case["id"]
        assert inputs["operating_temperature"] == pytest.approx(
            float(block["input.operating_temperature_k"])
        ), case["id"]
        assert inputs.get("amine", "dea") == block["input.amine"].lower(), case["id"]
        assert inputs.get("glycol_mass_fraction", 0.0) == pytest.approx(
            float(block["input.glycol_mass_fraction"])
        ), case["id"]
        if "acid_load" in inputs:
            assert inputs["acid_load"] == pytest.approx(
                float(block["input.acid_load_mg_per_l"]) * 1.0e-3
            ), case["id"]
        else:
            assert block["input.acid_load_mg_per_l"] == "absent", case["id"]
        if "acid_molar_mass" in inputs:
            assert inputs["acid_molar_mass"] == pytest.approx(
                float(block["input.acid_molar_mass_g_per_mol"]) * 1.0e-3
            ), case["id"]
        else:
            assert block["input.acid_molar_mass_g_per_mol"] == "absent", case["id"]


@pytest.mark.parametrize("backend", sorted(available()))
def test_every_case_matches_the_capture(backend: str) -> None:
    for case in SPEC["cases"]:
        block = _block(case)
        result = _run(case, backend)
        context = case["id"]
        _close(result.pka_at_measurement, float(block["result.pka_at_measurement"]), context)
        _close(
            result.measured_ph_at_zero_margin,
            float(block["result.measured_ph_at_zero_margin"]),
            context,
        )
        _close(
            result.free_base_fraction_as_found,
            float(block["result.free_base_fraction_as_found"]),
            context,
        )
        _close(
            result.free_base_fraction_at_zero_margin,
            float(block["result.free_base_fraction_at_zero_margin"]),
            context,
        )
        _close(
            float(result.reserve_spent_fraction),
            float(block["result.reserve_spent_fraction"]),
            context,
        )
        _close(
            float(result.reserve_remaining_fraction),
            float(block["result.reserve_remaining_fraction"]),
            context,
        )
        for field, capture_key, unit, scale in (
            (
                "remaining_acid_capacity",
                "result.remaining_acid_capacity_mg_per_l",
                "kg/m**3",
                1.0e-3,
            ),
            (
                "remaining_acid_capacity_molar",
                "result.remaining_acid_capacity_mmol_per_l",
                "mol/m**3",
                1.0,
            ),
            (
                "derived_amine_inventory",
                "result.derived_amine_inventory_mmol_per_l",
                "mol/m**3",
                1.0,
            ),
        ):
            value = getattr(result, field)
            captured = block[capture_key]
            if captured == "NaN":
                assert value is None, f"{context} ({field})"
            else:
                assert value is not None, f"{context} ({field})"
                _close(
                    float(value.to(unit).magnitude),
                    float(captured) * scale,
                    f"{context} ({field})",
                )


@pytest.mark.parametrize("backend", sorted(available()))
def test_optional_outputs_disappear_as_the_class_nan_does(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        no_acid = amine_alkaline_reserve(
            8.7, 293.15 * ureg.kelvin, 423.15 * ureg.kelvin, amine="dea"
        )
        acid_only = amine_alkaline_reserve(
            8.7,
            293.15 * ureg.kelvin,
            423.15 * ureg.kelvin,
            amine="dea",
            acid_load=ureg.Quantity(0.31, "kg/m**3"),
        )
        molar_only = amine_alkaline_reserve(
            8.7,
            293.15 * ureg.kelvin,
            423.15 * ureg.kelvin,
            amine="dea",
            acid_molar_mass=ureg.Quantity(0.05203, "kg/mol"),
        )
    assert no_acid.remaining_acid_capacity is None
    assert no_acid.remaining_acid_capacity_molar is None
    assert no_acid.derived_amine_inventory is None
    assert acid_only.remaining_acid_capacity is not None
    assert acid_only.remaining_acid_capacity_molar is None
    assert acid_only.derived_amine_inventory is None
    assert molar_only.remaining_acid_capacity is None
    assert molar_only.remaining_acid_capacity_molar is None
    assert molar_only.derived_amine_inventory is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_bisection_and_the_unclamped_outputs_match_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        cooler = amine_alkaline_reserve(
            8.7, 293.15 * ureg.kelvin, 373.15 * ureg.kelvin, amine="dea"
        )
        low = amine_alkaline_reserve(
            6.5,
            293.15 * ureg.kelvin,
            423.15 * ureg.kelvin,
            amine="dea",
            acid_load=ureg.Quantity(0.31, "kg/m**3"),
            acid_molar_mass=ureg.Quantity(0.05203, "kg/mol"),
        )
    _close(cooler.measured_ph_at_zero_margin, 7.813005136908172, "dea at 100 C")
    assert low.reserve_spent_fraction is not None and low.reserve_spent_fraction > 1.0
    assert low.remaining_acid_capacity is not None
    assert float(low.remaining_acid_capacity.to("kg/m**3").magnitude) < 0.0
    assert any("below neutrality" in warning.message for warning in low.warnings)


@pytest.mark.parametrize("backend", sorted(available()))
def test_warnings_include_the_range_fields_and_the_basis_notes(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = amine_alkaline_reserve(
            8.7,
            293.15 * ureg.kelvin,
            443.15 * ureg.kelvin,
            amine="dea",
            glycol_mass_fraction=0.45,
        )
    fields = {
        warning.field
        for warning in result.warnings
        if warning.code == WarningCode.OUT_OF_VALID_RANGE
    }
    assert "operating_temperature" in fields
    assert "glycol_mass_fraction" in fields
    messages = " ".join(w.message for w in result.warnings)
    assert "ideal" in messages.lower()
    assert "dominant titrant" in messages


def test_the_refusals() -> None:
    good_t = 293.15 * ureg.kelvin
    good_op = 423.15 * ureg.kelvin
    with pytest.raises(InvalidInputError):
        amine_alkaline_reserve(8.7, good_t, good_op, amine="tea")
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(8.7, good_t, good_op, acid_load=ureg.Quantity(0.0, "kg/m**3"))
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(8.7, good_t, good_op, acid_load=ureg.Quantity(-1.0, "kg/m**3"))
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(8.7, good_t, good_op, acid_molar_mass=ureg.Quantity(0.0, "kg/mol"))
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(-0.1, good_t, good_op)
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(8.7, 0.0 * ureg.kelvin, good_op)
    with pytest.raises(OutOfRangeError):
        amine_alkaline_reserve(8.7, good_t, good_op, glycol_mass_fraction=1.1)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(amine_alkaline_reserve).parameters)
    assert accepted == declared, sorted(declared - accepted)
