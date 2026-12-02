"""The two translated-volume mirrors agree with the Rust kernels."""

from __future__ import annotations

from typing import Any

import pytest

import azoth._core as core
from azoth import ureg
from azoth.eos.reference.pr_volcor_phase import pr_volcor_phase
from azoth.eos.reference.srk_volcor_phase import srk_volcor_phase

pytestmark = pytest.mark.requires_rust

Q = ureg.Quantity

_COMPONENTS = ["methane", "ethane", "n-butane"]
_X = [0.7, 0.2, 0.1]


@pytest.mark.parametrize(
    ("python_impl", "rust_impl"),
    [
        (srk_volcor_phase, core.srk_volcor_phase),
        (pr_volcor_phase, core.pr_volcor_phase),
    ],
    ids=["srk", "pr"],
)
def test_the_two_kernels_agree(python_impl: Any, rust_impl: Any) -> None:
    python_result = python_impl(_COMPONENTS, Q(298.15, "K"), Q(30.0, "bar"), _X, "vapour")
    rust_result = rust_impl(_COMPONENTS, 298.15, 3.0e6, _X, "vapour")
    assert python_result.z_factor == pytest.approx(rust_result.z_factor, rel=1e-9)
    for py_value, rs_value in zip(python_result.ln_phi, rust_result.ln_phi, strict=True):
        assert py_value == pytest.approx(rs_value, rel=1e-9)
    # The translations are the two shifts: the SRK one and the negative PR one.
    assert python_result.translation.magnitude == pytest.approx(
        rust_result.translation.magnitude_si, rel=1e-6
    )
