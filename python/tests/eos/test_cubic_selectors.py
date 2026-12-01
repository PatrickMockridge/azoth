"""The eleven selector phase mirrors agree with the Rust kernels.

Each ``System*`` selector class is a cubic selection; the two implementations resolve the
same databank and take the same root, so they agree to machine precision.
"""

from __future__ import annotations

from typing import Any

import pytest

import azoth._core as core
from azoth import ureg
from azoth.eos.reference.pr78_phase import pr78_phase
from azoth.eos.reference.pr_danesh_phase import pr_danesh_phase
from azoth.eos.reference.pr_delft1998_phase import pr_delft1998_phase
from azoth.eos.reference.pr_gassem_phase import pr_gassem_phase
from azoth.eos.reference.pr_lee_kesler_phase import pr_lee_kesler_phase
from azoth.eos.reference.pr_matcop_phase import pr_matcop_phase
from azoth.eos.reference.rk_phase import rk_phase
from azoth.eos.reference.srk_matcop_phase import srk_matcop_phase
from azoth.eos.reference.srk_phase import srk_phase
from azoth.eos.reference.srk_schwartzentruber_phase import srk_schwartzentruber_phase
from azoth.eos.reference.srk_twucoon_phase import srk_twucoon_phase

pytestmark = pytest.mark.requires_rust

Q = ureg.Quantity

_COMPONENTS = ["methane", "ethane", "n-butane"]
_X = [0.7, 0.2, 0.1]

_CASES = [
    (srk_phase, core.srk_phase),
    (pr78_phase, core.pr78_phase),
    (pr_delft1998_phase, core.pr_delft1998_phase),
    (pr_gassem_phase, core.pr_gassem_phase),
    (pr_danesh_phase, core.pr_danesh_phase),
    (pr_matcop_phase, core.pr_matcop_phase),
    (pr_lee_kesler_phase, core.pr_lee_kesler_phase),
    (srk_matcop_phase, core.srk_matcop_phase),
    (srk_schwartzentruber_phase, core.srk_schwartzentruber_phase),
    (srk_twucoon_phase, core.srk_twucoon_phase),
    (rk_phase, core.rk_phase),
]


@pytest.mark.parametrize(("python_impl", "rust_impl"), _CASES, ids=lambda f: f.__name__)
def test_the_two_kernels_agree(python_impl: Any, rust_impl: Any) -> None:
    python_result = python_impl(_COMPONENTS, Q(300.0, "K"), Q(50.0, "bar"), _X, "vapour")
    rust_result = rust_impl(_COMPONENTS, 300.0, 5.0e6, _X, "vapour")
    assert python_result.z_factor == pytest.approx(rust_result.z_factor, rel=1e-12)
    for py_value, rs_value in zip(python_result.ln_phi, rust_result.ln_phi, strict=True):
        assert py_value == pytest.approx(rs_value, rel=1e-12)
    assert python_result.molar_volume.magnitude == pytest.approx(
        rust_result.molar_volume.magnitude_si, rel=1e-12
    )
