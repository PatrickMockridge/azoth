"""The EOS-CG property vector at a fixed density, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import eos_cg_properties

Q = ureg.Quantity


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return eos_cg_properties(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_co2_case(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=["CO2"],
        T=Q(298.15, "K"),
        molar_density=Q(400.0, "mol/m**3"),
        z=[1.0],
    )
    assert abs(result.pressure.to("Pa").magnitude / 943519.8296206546 - 1.0) <= 1e-8
    assert abs(result.z_factor / 0.9515290285098041 - 1.0) <= 1e-8
    assert abs(result.h.to("J/mol").magnitude / -400.8399163094592 - 1.0) <= 1e-8
    assert abs(result.w.to("m/s").magnitude / 262.01092462582653 - 1.0) <= 1e-8
    assert abs(result.jt.to("K/Pa").magnitude / 1.0997000311856884e-05 - 1.0) <= 1e-8
    assert abs(result.kappa / 1.2808379690432008 - 1.0) <= 1e-8


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=["CO2"],
            T=Q(0.0, "K"),
            molar_density=Q(400.0, "mol/m**3"),
            z=[1.0],
        )
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=["CO2"],
            T=Q(298.15, "K"),
            molar_density=Q(0.0, "mol/m**3"),
            z=[1.0],
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["CO2"],
            T=Q(298.15, "K"),
            molar_density=Q(400.0, "mol/m**3"),
            z=[0.5],
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["unobtainium"],
            T=Q(298.15, "K"),
            molar_density=Q(400.0, "mol/m**3"),
            z=[1.0],
        )
