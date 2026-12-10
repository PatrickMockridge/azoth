"""The AGA8-DETAIL phase state, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import aga8_detail_phase

Q = ureg.Quantity


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return aga8_detail_phase(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_methane_case(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=["methane"],
        T=Q(300.0, "K"),
        P=Q(1.0e6, "Pa"),
        z=[1.0],
    )
    assert abs(result.molar_density.to("mol/m**3").magnitude / 407.7391690442111 - 1.0) <= 1e-8
    assert abs(result.molar_mass.to("kg/mol").magnitude / 0.016043 - 1.0) <= 1e-8
    assert abs(result.z_factor / 0.983240257322106 - 1.0) <= 1e-8
    assert abs(result.w.to("m/s").magnitude / 447.0166984644292 - 1.0) <= 1e-8


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_test_mix_molar_mass(backend: Literal["python", "rust"]) -> None:
    # DETAILTest pins the CH4/CO2/He 0.94/0.05/0.01 mixture at 17.320946 g/mol.
    result = call(
        backend,
        components=["methane", "CO2", "helium"],
        T=Q(300.0, "K"),
        P=Q(1.0e6, "Pa"),
        z=[0.94, 0.05, 0.01],
    )
    assert abs(result.molar_mass.to("kg/mol").magnitude / 0.017320946 - 1.0) <= 1e-9


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(OutOfRangeError):
        call(backend, components=["methane"], T=Q(0.0, "K"), P=Q(1.0e6, "Pa"), z=[1.0])
    with pytest.raises(OutOfRangeError):
        call(backend, components=["methane"], T=Q(300.0, "K"), P=Q(0.0, "Pa"), z=[1.0])
    with pytest.raises(InvalidInputError):
        call(backend, components=["methane"], T=Q(300.0, "K"), P=Q(1.0e6, "Pa"), z=[0.5])
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["unobtainium"],
            T=Q(300.0, "K"),
            P=Q(1.0e6, "Pa"),
            z=[1.0],
        )
