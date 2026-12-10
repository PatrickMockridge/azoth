"""The EOS-CG phase state on the caller's root, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import eos_cg_eos_phase

Q = ureg.Quantity


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return eos_cg_eos_phase(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_co2_gas_case(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=["CO2"],
        T=Q(298.15, "K"),
        P=Q(1.0e6, "Pa"),
        z=[1.0],
        compressed_phase="vapour",
    )
    assert abs(result.molar_density.to("mol/m**3").magnitude / 425.29057867912405 - 1.0) <= 1e-8
    assert abs(result.z_factor / 0.9485172625063629 - 1.0) <= 1e-8
    assert abs(result.pressure.to("Pa").magnitude / 1.0e6 - 1.0) <= 1e-8
    assert abs(result.cp.to("J/(mol*K)").magnitude / 40.5303424446541 - 1.0) <= 1e-8


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=["CO2"],
            T=Q(0.0, "K"),
            P=Q(1.0e6, "Pa"),
            z=[1.0],
            compressed_phase="vapour",
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["CO2"],
            T=Q(298.15, "K"),
            P=Q(1.0e6, "Pa"),
            z=[1.0],
            compressed_phase="supercritical",
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["unobtainium"],
            T=Q(298.15, "K"),
            P=Q(1.0e6, "Pa"),
            z=[1.0],
            compressed_phase="vapour",
        )
