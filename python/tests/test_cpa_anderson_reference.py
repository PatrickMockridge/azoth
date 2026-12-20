"""The Anderson-accelerated Statoil CPA reference agrees with the capture and the nested solve."""

from __future__ import annotations

import pytest

from azoth.core.units import ureg
from azoth.eos.reference.srk_cpa_statoil_anderson_phase import (
    srk_cpa_statoil_anderson_phase,
)
from azoth.eos.reference.srk_cpa_statoil_phase import srk_cpa_statoil_phase


def test_anderson_matches_the_capture() -> None:
    state = srk_cpa_statoil_anderson_phase(
        ["water", "methanol"],
        356.0 * ureg.kelvin,
        1.0 * ureg.bar,
        [0.6, 0.4],
        "liquid",
    )
    assert state.z_factor == pytest.approx(0.0009409128237829593, rel=2.0e-5)
    assert state.h_res.magnitude == pytest.approx(-39247.98534242296, rel=2.0e-5)
    assert state.s_res.magnitude == pytest.approx(-109.47322094548426, rel=2.0e-5)


def test_anderson_equals_the_statoil_model() -> None:
    components = ["water", "methanol"]
    anderson = srk_cpa_statoil_anderson_phase(
        components, 340.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "vapour"
    )
    statoil = srk_cpa_statoil_phase(
        components, 340.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "vapour"
    )
    assert anderson.z_factor == pytest.approx(statoil.z_factor, rel=1.0e-10)
