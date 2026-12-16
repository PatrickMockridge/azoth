"""`eos.solid_density`: the solid physical-properties density against the capture."""

from __future__ import annotations

import inspect

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import solid_density

Q = ureg.Quantity
MODEL_ID = "eos.solid_density"
SPEC = _models_gen.model(MODEL_ID)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(solid_density).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_volume_correction_and_asphaltene_cases(backend: str) -> None:
    for case in SPEC["cases"]:
        with use_backend(backend):  # type: ignore[arg-type]
            result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
        assert result.density.to("kg/m**3").magnitude == pytest.approx(
            case["expected"]["density"], rel=float(case["tolerance"])
        ), case["id"]


def test_the_asphaltene_branch_requires_phase_density() -> None:
    with pytest.raises(InvalidInputError):
        solid_density(
            ["argon"],
            [1.0],
            Q(2.39545690249036e-05, "m**3/mol"),
            [Q(0.0, "m**3/mol")],
            True,
            "asphaltene",
        )
