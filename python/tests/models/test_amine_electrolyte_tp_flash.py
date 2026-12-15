"""`reactions.amine_electrolyte_tp_flash`: coupled MDEA/CO2/water TP flash."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError

MODEL_ID = "reactions.amine_electrolyte_tp_flash"
COMPONENTS = ["CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"]
MOLES = [
    0.05253143794423183,
    0.8686714051394204,
    0.13132859486057957,
    1e-20,
    1e-20,
    1e-20,
    1e-20,
    1e-20,
]


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


@pytest.mark.parametrize("backend", sorted(available()))
def test_foreign_chemistry_is_refused(backend: str) -> None:
    for chemistry in (
        "mea_co2_water",
        "dea_co2_water",
        "mdea_co2_h2s_water",
        "mdea_piperazine_co2_water",
    ):
        with pytest.raises(InvalidInputError, match="chemistry"):
            _run(
                backend,
                chemistry=chemistry,
                components=COMPONENTS,
                moles=[_q(value, "mol") for value in MOLES],
                T=_q(313.15, "K"),
                P=_q(101325.0, "Pa"),
            )


@pytest.mark.parametrize("backend", sorted(available()))
def test_malformed_inputs_are_refused(backend: str) -> None:
    with pytest.raises(InvalidInputError, match="moles"):
        _run(
            backend,
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in MOLES[:-1]],
            T=_q(313.15, "K"),
            P=_q(101325.0, "Pa"),
        )
    bad = list(MOLES)
    bad[0] = 0.0
    with pytest.raises(InvalidInputError, match="amount 0"):
        _run(
            backend,
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in bad],
            T=_q(313.15, "K"),
            P=_q(101325.0, "Pa"),
        )
    with pytest.raises(AzothError):
        _run(
            backend,
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in MOLES],
            T=_q(0.0, "K"),
            P=_q(101325.0, "Pa"),
        )
