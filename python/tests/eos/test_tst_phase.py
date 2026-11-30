"""TST's two kernels agree where the oracle's iterative root cannot decide.

The case tolerance is 1e-4 because NeqSim solves the phase volume iteratively while both
kernels take the analytic root. That tolerance would hide a mirror divergence, so this
test holds the two kernels to machine precision directly.
"""

from __future__ import annotations

import pytest

import azoth._core as core
from azoth import ureg
from azoth.eos.reference.tst_phase import tst_phase as python_tst_phase

pytestmark = pytest.mark.requires_rust

Q = ureg.Quantity


@pytest.mark.parametrize(
    ("temperature", "phase"),
    [(300.0, "vapour"), (250.0, "liquid")],
)
def test_the_two_kernels_agree(temperature: float, phase: str) -> None:
    components = ["methane", "ethane", "propane"]
    x = [0.5, 0.3, 0.2]
    python_result = python_tst_phase(components, Q(temperature, "K"), Q(50.0, "bar"), x, phase)
    rust_result = core.tst_phase(components, temperature, 5.0e6, x, phase)
    assert python_result.z_factor == pytest.approx(rust_result.z_factor, rel=1e-12)
    for py_value, rs_value in zip(python_result.ln_phi, rust_result.ln_phi, strict=True):
        assert py_value == pytest.approx(rs_value, rel=1e-12)
