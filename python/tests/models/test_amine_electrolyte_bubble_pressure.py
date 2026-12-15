"""`reactions.amine_electrolyte_bubble_pressure`: coupled incipient-vapour pressure."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError, PropertyUnavailableError

MODEL_ID = "reactions.amine_electrolyte_bubble_pressure"
COMPONENTS = ["CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"]
MOLES = [
    0.026265718972115916,
    0.8686714051394204,
    0.13132859486057957,
    1e-20,
    1e-20,
    1e-20,
    1e-20,
    1e-20,
]
L04_353K = [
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
        )
    bad = list(MOLES)
    bad[1] = -1.0
    with pytest.raises(InvalidInputError, match="amount 1"):
        _run(
            backend,
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in bad],
            T=_q(313.15, "K"),
        )
    with pytest.raises(AzothError):
        _run(
            backend,
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in MOLES],
            T=_q(0.0, "K"),
        )


def test_second_liquid_state_is_refused_in_rust() -> None:
    if "rust" not in available():
        pytest.skip("the Rust backend is not built")
    with pytest.raises(PropertyUnavailableError, match="tangent-plane trial is unstable"):
        _run(
            "rust",
            chemistry="mdea_co2_water",
            components=COMPONENTS,
            moles=[_q(value, "mol") for value in L04_353K],
            T=_q(353.15, "K"),
        )


def test_python_screen_refuses_the_captured_353k_liquid() -> None:
    from azoth.reactions.reference import _amine_electrolyte_coupled as coupled
    from azoth.reactions.reference.amine_electrolyte_speciation import _Context

    liquid = [
        0.010660768075200814,
        0.7769049034614792,
        0.12981303662417698,
        0.0001154945447641466,
        0.04119515215661773,
        7.451453272821832e-10,
        0.04131064282899833,
        1.5636175614139132e-09,
    ]
    vapour = [
        0.9905396712324099,
        0.00945851274548916,
        1.8190032118897418e-06,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ]
    context = _Context(COMPONENTS, 353.15, 7886027.341660623)
    state = context.phase_state(liquid, liquid=True)
    with pytest.raises(PropertyUnavailableError, match="tangent-plane trial is unstable"):
        coupled.screen_second_liquid(context, liquid, state.ln_phi, vapour)
