"""``process.pipe_specification`` against its capture."""

from __future__ import annotations

import inspect

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.process import pipe_specification

MODEL_ID = "process.pipe_specification"
SPEC = _models_gen.model(MODEL_ID)

Q = ureg.Quantity


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(pipe_specification).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_captured_sizes_match(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = pipe_specification(Q(8.0, "in"), "LD201")
        assert result.inside_diameter.to("m").magnitude == pytest.approx(0.1551, rel=1e-12)
        assert result.wall_thickness.to("m").magnitude == pytest.approx(0.032, rel=1e-12)
        result = pipe_specification(Q(12.0, "in"), "FD772")
        assert result.inside_diameter.to("m").magnitude == pytest.approx(0.28894, rel=1e-12)
        assert result.wall_thickness.to("m").magnitude == pytest.approx(0.01748, rel=1e-12)
        result = pipe_specification(Q(16.0, "in"), "BC21A")
        assert result.inside_diameter.to("m").magnitude == pytest.approx(0.381, rel=1e-12)
        assert result.wall_thickness.to("m").magnitude == pytest.approx(0.0127, rel=1e-12)


@pytest.mark.parametrize("backend", sorted(available()))
def test_schedules_are_trimmed_and_case_insensitive(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = pipe_specification(Q(8.0, "in"), "  ld201  ")
        assert result.inside_diameter.to("m").magnitude == pytest.approx(0.1551, rel=1e-12)
        assert result.wall_thickness.to("m").magnitude == pytest.approx(0.032, rel=1e-12)


@pytest.mark.parametrize("backend", sorted(available()))
def test_refusals(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        for nominal in [0.0, -1.0]:
            with pytest.raises((InvalidInputError, OutOfRangeError)):
                pipe_specification(Q(nominal, "in"), "LD201")
        for schedule in ["", "  ", "XYZ", "ID", "Size", "OD", "TS31A"]:
            with pytest.raises(InvalidInputError):
                pipe_specification(Q(8.0, "in"), schedule)
        with pytest.raises(InvalidInputError):
            pipe_specification(Q(5.0, "in"), "LD201")
        with pytest.raises(InvalidInputError):
            pipe_specification(Q(26.0, "in"), "LD201")
        with pytest.raises(InvalidInputError):
            pipe_specification(Q(16.0, "in"), "FD772")
        with pytest.raises(InvalidInputError):
            pipe_specification(Q(6.0000001, "in"), "LD201")
