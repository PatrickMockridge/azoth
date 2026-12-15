"""`reactions.amine_system_bubble_point`: bubble point and rigorous CO2 partial pressure."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError

MODEL_ID = "reactions.amine_system_bubble_point"


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


@pytest.mark.parametrize("backend", sorted(available()))
def test_unsupported_configurations_are_refused(backend: str) -> None:
    for amine_type in ("mea", "dea", "amdea"):
        with pytest.raises(InvalidInputError, match="amine_type"):
            _run(
                backend,
                amine_type=amine_type,
                amine_mass_fraction=0.3,
                co2_loading=0.4,
            )
    with pytest.raises(InvalidInputError, match="h2s_loading"):
        _run(
            backend,
            amine_type="mdea",
            amine_mass_fraction=0.5,
            co2_loading=0.2,
            h2s_loading=0.1,
        )
    with pytest.raises(InvalidInputError, match="piperazine_mass_fraction"):
        _run(
            backend,
            amine_type="mdea",
            amine_mass_fraction=0.5,
            co2_loading=0.2,
            piperazine_mass_fraction=0.05,
        )


@pytest.mark.parametrize("backend", sorted(available()))
def test_out_of_range_inputs_are_refused(backend: str) -> None:
    with pytest.raises(AzothError):
        _run(
            backend,
            amine_type="mdea",
            temperature=_q(0.0, "K"),
            amine_mass_fraction=0.5,
            co2_loading=0.2,
        )


def test_the_failed_loading_is_an_absent_answer_in_rust() -> None:
    if "rust" not in available():
        pytest.skip("the Rust backend is not built")
    result = _run(
        "rust",
        amine_type="mdea",
        temperature=_q(313.15, "K"),
        pressure=_q(101325.0, "Pa"),
        amine_mass_fraction=0.5,
        co2_loading=0.4,
    )
    assert result.bubble_pressure is None
    assert result.co2_partial_pressure_rigorous is None
