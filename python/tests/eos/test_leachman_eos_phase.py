"""The Leachman phase surface's branch behaviour, on both backends.

The registry cases pin the arithmetic; these tests pin the things a case cannot say: the
two roots at one temperature and pressure, the liquid-request gate at the critical
temperature, and the refusals.
"""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError, SolverNotConvergedError
from azoth.eos import leachman_eos_phase

Q = ureg.Quantity


def call(
    t: float, p: float, backend: Literal["python", "rust"], root: str, ht: str = "para"
) -> Any:
    with use_backend(backend):
        return leachman_eos_phase(
            T=Q(t, "K"), P=Q(p, "Pa"), hydrogen_type=ht, compressed_phase=root
        )


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_liquid_root_is_the_dense_one(backend: Literal["python", "rust"]) -> None:
    vapour = call(14.4, 1.88e6, backend, "vapour")
    liquid = call(14.4, 1.88e6, backend, "liquid")
    vapour_volume = vapour.molar_volume.to("m**3/mol").magnitude
    liquid_volume = liquid.molar_volume.to("m**3/mol").magnitude
    assert liquid_volume * 2.0 < vapour_volume
    assert liquid.z_factor < vapour.z_factor


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_a_liquid_request_above_the_critical_temperature_takes_the_single_root(
    backend: Literal["python", "rust"],
) -> None:
    vapour = call(400.0, 1.0e7, backend, "vapour", ht="normal")
    liquid = call(400.0, 1.0e7, backend, "liquid", ht="normal")
    assert vapour.z_factor == liquid.z_factor
    assert (
        vapour.molar_volume.to("m**3/mol").magnitude == liquid.molar_volume.to("m**3/mol").magnitude
    )
    assert vapour.ln_phi == liquid.ln_phi


def test_the_two_backends_agree() -> None:
    states = [
        (300.0, 1.0e6, "normal", "vapour"),
        (13.8033, 7042.0, "para", "liquid"),
        (14.4, 1.88e6, "para", "liquid"),
        (40.0, 5.0e6, "normal", "liquid"),
    ]
    for t, p, ht, root in states:
        python_side = call(t, p, "python", root, ht=ht)
        rust_side = call(t, p, "rust", root, ht=ht)
        for field in ("z_factor", "ln_phi", "kappa"):
            left = getattr(python_side, field)
            right = getattr(rust_side, field)
            assert abs(left / right - 1.0) <= 1e-11, f"{field} differs at {t} K"
        for field, unit in (
            ("molar_volume", "m**3/mol"),
            ("u", "J/mol"),
            ("h", "J/mol"),
            ("s", "J/(mol*K)"),
            ("cv", "J/(mol*K)"),
            ("cp", "J/(mol*K)"),
            ("g", "J/mol"),
            ("w", "m/s"),
        ):
            left = getattr(python_side, field).to(unit).magnitude
            right = getattr(rust_side, field).to(unit).magnitude
            assert abs(left / right - 1.0) <= 1e-11, f"{field} differs at {t} K"


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(InvalidInputError):
        call(300.0, 1.0e6, backend, "vapour", ht="unobtainium")
    with pytest.raises(InvalidInputError):
        call(300.0, 1.0e6, backend, "supercritical", ht="normal")
    with pytest.raises(OutOfRangeError):
        call(0.0, 1.0e6, backend, "vapour", ht="normal")
    with pytest.raises(OutOfRangeError):
        call(300.0, 0.0, backend, "vapour", ht="normal")
    with pytest.raises(SolverNotConvergedError):
        call(20.0, 1.0e14, backend, "liquid", ht="para")
