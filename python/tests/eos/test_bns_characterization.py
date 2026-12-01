"""``eos.bns_characterization``'s mirror agrees with the Rust kernel."""

from __future__ import annotations

from typing import Any, cast

import pytest

import azoth._core as core
from azoth.core.errors import OutOfRangeError
from azoth.eos.reference.bns_characterization import bns_characterization

pytestmark = pytest.mark.requires_rust


def _si(value: Any) -> float:
    if hasattr(value, "magnitude_si"):
        return cast(float, value.magnitude_si)
    if hasattr(value, "magnitude"):
        return cast(float, value.magnitude)
    return cast(float, value)


def test_the_two_kernels_agree() -> None:
    python_result = bns_characterization(0.65, 0.02, 0.01, 0.01, 0.0, 0.005, "gas_condensate")
    rust_result = core.bns_characterization(0.65, 0.02, 0.01, 0.01, 0.0, 0.005, "gas_condensate")
    assert python_result.component_count == rust_result.component_count
    assert python_result.hydrocarbon_sg == pytest.approx(rust_result.hydrocarbon_sg, rel=1e-12)
    for field in (
        "x",
        "tc",
        "pc",
        "molar_mass",
        "acentric_factor",
        "omega_a",
        "omega_b",
        "volume_shift",
        "cp_a",
        "cp_b",
        "cp_c",
        "cp_d",
        "cp_e",
    ):
        for py_value, rs_value in zip(
            getattr(python_result, field), getattr(rust_result, field), strict=True
        ):
            assert _si(py_value) == pytest.approx(_si(rs_value), rel=1e-12, abs=1e-15)


def test_a_bad_composition_is_refused() -> None:
    with pytest.raises(OutOfRangeError):
        bns_characterization(0.65, -0.01, 0.0, 0.0, 0.0, 0.0, "gas_condensate")
