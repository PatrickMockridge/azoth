"""The GERG-water Peng-Robinson phase state, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import gerg_water_phase

Q = ureg.Quantity


def call(backend: Literal["python", "rust"], **kwargs: Any) -> Any:
    with use_backend(backend):
        return gerg_water_phase(**kwargs)


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_cold_water_case(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        components=["water"],
        T=Q(250.0, "K"),
        P=Q(1.0e5, "Pa"),
        x=[1.0],
        compressed_phase="liquid",
    )
    assert abs(result.z_factor / 0.0009922974715550219 - 1.0) <= 1e-8
    assert abs(result.ln_phi[0] / -7.184302692064901 - 1.0) <= 1e-8
    assert abs(result.h_res.to("J/mol").magnitude / -51344.32888327288 - 1.0) <= 1e-8
    assert abs(result.s_res.to("J/(mol*K)").magnitude / -145.64370308498988 - 1.0) <= 1e-8
    assert abs(result.cp_res.to("J/(mol*K)").magnitude / 12.30992943346618 - 1.0) <= 1e-8
    assert (
        abs(result.molar_volume.to("m**3/mol").magnitude / 2.0626049297925146e-05 - 1.0)
        <= 1e-8
    )


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            components=["water"],
            T=Q(0.0, "K"),
            P=Q(1.0e5, "Pa"),
            x=[1.0],
            compressed_phase="liquid",
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["water"],
            T=Q(250.0, "K"),
            P=Q(1.0e5, "Pa"),
            x=[1.0],
            compressed_phase="supercritical",
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            components=["water"],
            T=Q(250.0, "K"),
            P=Q(1.0e5, "Pa"),
            x=[0.5],
            compressed_phase="liquid",
        )
