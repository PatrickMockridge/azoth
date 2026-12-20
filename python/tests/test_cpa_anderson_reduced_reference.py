"""The site-reduced Anderson Statoil CPA reference agrees with the capture and the parent."""

from __future__ import annotations

import pytest

from azoth.core.units import ureg
from azoth.eos.reference.srk_cpa_statoil_anderson_phase import (
    srk_cpa_statoil_anderson_phase,
)
from azoth.eos.reference.srk_cpa_statoil_anderson_reduced_phase import (
    srk_cpa_statoil_anderson_reduced_phase,
)
from azoth.eos.reference.srk_cpa_statoil_phase import srk_cpa_statoil_phase


def test_reduced_anderson_matches_the_capture() -> None:
    state = srk_cpa_statoil_anderson_reduced_phase(
        ["water", "methanol"],
        356.0 * ureg.kelvin,
        1.0 * ureg.bar,
        [0.6, 0.4],
        "liquid",
    )
    assert state.z_factor == pytest.approx(0.0009409128237829594, rel=2.0e-5)
    assert state.h_res.magnitude == pytest.approx(-39247.985342422864, rel=2.0e-5)
    assert state.s_res.magnitude == pytest.approx(-109.47322094548481, rel=2.0e-5)


def test_reduced_anderson_equals_the_parent_models() -> None:
    components = ["water", "methanol"]
    reduced = srk_cpa_statoil_anderson_reduced_phase(
        components, 340.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "vapour"
    )
    statoil = srk_cpa_statoil_phase(
        components, 340.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "vapour"
    )
    mixing = srk_cpa_statoil_anderson_phase(
        components, 340.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "vapour"
    )
    assert reduced.z_factor == pytest.approx(statoil.z_factor, rel=1.0e-10)
    assert reduced.z_factor == pytest.approx(mixing.z_factor, rel=1.0e-10)


def test_pure_methanol_takes_the_no_reduction_path() -> None:
    reduced = srk_cpa_statoil_anderson_reduced_phase(
        ["methanol"], 300.0 * ureg.kelvin, 10.0 * ureg.bar, [1.0], "liquid"
    )
    statoil = srk_cpa_statoil_phase(
        ["methanol"], 300.0 * ureg.kelvin, 10.0 * ureg.bar, [1.0], "liquid"
    )
    assert reduced.z_factor == statoil.z_factor
    assert reduced.h_res.magnitude == statoil.h_res.magnitude
    assert reduced.s_res.magnitude == statoil.s_res.magnitude
