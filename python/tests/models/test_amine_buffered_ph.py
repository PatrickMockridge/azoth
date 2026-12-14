"""`eos.amine_buffered_ph`: the values and warnings the probe capture pins."""

from __future__ import annotations

import inspect
from pathlib import Path
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.core.result import AlkalineMarginVerdict
from azoth.core.warnings import WarningCode
from azoth.eos import amine_buffered_ph

MODEL_ID = "eos.amine_buffered_ph"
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


@pytest.mark.parametrize("backend", sorted(available()))
def test_every_case_matches_the_capture(backend: str) -> None:
    for case in SPEC["cases"]:
        block = _block(case)
        result = _run(case, backend)
        context = case["id"]
        _close(result.pka_at_measurement, float(block["result.pka_at_measurement"]), context)
        _close(result.pka_at_operating, float(block["result.pka_at_operating"]), context)
        _close(result.ph_shift, float(block["result.ph_shift"]), context)
        _close(result.operating_ph, float(block["result.operating_ph"]), context)
        _close(
            result.neutral_ph_at_measurement,
            float(block["result.neutral_ph_at_measurement"]),
            context,
        )
        _close(
            result.neutral_ph_at_operating,
            float(block["result.neutral_ph_at_operating"]),
            context,
        )
        _close(
            result.margin_at_measurement,
            float(block["result.margin_at_measurement"]),
            context,
        )
        _close(
            result.margin_at_operating,
            float(block["result.margin_at_operating"]),
            context,
        )
        _close(result.margin_loss, float(block["result.margin_loss"]), context)
        assert isinstance(result.verdict, AlkalineMarginVerdict), context
        assert result.verdict.value == block["result.verdict"].lower(), context


@pytest.mark.parametrize("backend", sorted(available()))
def test_warnings_follow_the_class_conditions(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        clean = amine_buffered_ph(
            8.7,
            298.15 * ureg.kelvin,
            423.15 * ureg.kelvin,
            glycol_mass_fraction=0.05,
        )
        hot = amine_buffered_ph(
            8.7,
            293.15 * ureg.kelvin,
            443.15 * ureg.kelvin,
            glycol_mass_fraction=0.45,
        )
    assert not any(
        w.code == WarningCode.OUT_OF_VALID_RANGE and w.field == "operating_temperature"
        for w in clean.warnings
    )
    assert not any(
        w.code == WarningCode.OUT_OF_VALID_RANGE and w.field == "glycol_mass_fraction"
        for w in clean.warnings
    )
    assert any(
        w.code == WarningCode.OUT_OF_VALID_RANGE and w.field == "operating_temperature"
        for w in hot.warnings
    )
    assert any(
        w.code == WarningCode.OUT_OF_VALID_RANGE and w.field == "glycol_mass_fraction"
        for w in hot.warnings
    )
    assert any("activity coefficients" in w.message for w in clean.warnings)
    assert any("activity coefficients" in w.message for w in hot.warnings)


def test_the_refusals() -> None:
    good_t = 293.15 * ureg.kelvin
    good_op = 423.15 * ureg.kelvin
    with pytest.raises(InvalidInputError):
        amine_buffered_ph(8.7, good_t, good_op, amine="tea")
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(-0.1, good_t, good_op)
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(14.1, good_t, good_op)
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(8.7, 0.0 * ureg.kelvin, good_op)
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(8.7, good_t, 0.0 * ureg.kelvin)
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(8.7, good_t, good_op, glycol_mass_fraction=-0.1)
    with pytest.raises(OutOfRangeError):
        amine_buffered_ph(8.7, good_t, good_op, glycol_mass_fraction=1.1)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(amine_buffered_ph).parameters)
    assert accepted == declared, sorted(declared - accepted)
