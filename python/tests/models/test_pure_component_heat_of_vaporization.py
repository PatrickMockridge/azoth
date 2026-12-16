"""`eos.pure_component_heat_of_vaporization`: the databank coefficients against the capture."""

from __future__ import annotations

import inspect

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import (
    pure_component_heat_of_vaporization,
    use_extended_component_database,
)

Q = ureg.Quantity
MODEL_ID = "eos.pure_component_heat_of_vaporization"
SPEC = _models_gen.model(MODEL_ID)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(pure_component_heat_of_vaporization).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_captured_standard_cases(backend: str) -> None:
    for case in SPEC["cases"]:
        with use_backend(backend):  # type: ignore[arg-type]
            result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
        tolerance = float(case["tolerance"])
        assert result.hov.to("J/mol").magnitude == pytest.approx(
            case["expected"]["hov"], rel=tolerance
        ), case["id"]


@pytest.mark.parametrize("backend", sorted(available()))
def test_an_extended_component_uses_the_extended_table(backend: str) -> None:
    try:
        use_extended_component_database(True)
        with use_backend(backend):  # type: ignore[arg-type]
            result = pure_component_heat_of_vaporization(["glucose"], Q(300.0, "K"))
        assert result.hov.to("J/mol").magnitude == pytest.approx(45292.4986712462, rel=1e-9)
    finally:
        use_extended_component_database(False)


def test_bad_components_and_states_are_refused() -> None:
    with pytest.raises(InvalidInputError):
        pure_component_heat_of_vaporization(["nC16", "nC16"], Q(300.0, "K"))
    with pytest.raises(OutOfRangeError):
        pure_component_heat_of_vaporization(["methane"], Q(300.0, "K"))
