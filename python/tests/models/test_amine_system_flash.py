"""`reactions.amine_system_flash`: ``AmineSystem.runTPflash`` on the coupled slate."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError

MODEL_ID = "reactions.amine_system_flash"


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
            co2_loading=0.4,
            h2s_loading=0.1,
        )
    with pytest.raises(InvalidInputError, match="piperazine_mass_fraction"):
        _run(
            backend,
            amine_type="mdea",
            amine_mass_fraction=0.5,
            co2_loading=0.4,
            piperazine_mass_fraction=0.05,
        )
    with pytest.raises(InvalidInputError, match="amine_type"):
        _run(backend, amine_type="tea", amine_mass_fraction=0.5, co2_loading=0.4)


@pytest.mark.parametrize("backend", sorted(available()))
def test_out_of_range_inputs_are_refused(backend: str) -> None:
    with pytest.raises(AzothError):
        _run(
            backend,
            amine_type="mdea",
            temperature=_q(0.0, "K"),
            amine_mass_fraction=0.5,
            co2_loading=0.4,
        )
    with pytest.raises(AzothError):
        _run(
            backend,
            amine_type="mdea",
            amine_mass_fraction=0.5,
            co2_loading=-0.1,
        )
