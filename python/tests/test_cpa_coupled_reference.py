"""The four coupled Statoil CPA references agree with the capture, the parent and their paths."""

from __future__ import annotations

from dataclasses import replace
from typing import Any

import pytest

from azoth.core.units import ureg
from azoth.eos import components as databank
from azoth.eos.reference._coupled_site_solver import (
    BROYDEN_IMPLICIT,
    FULLY_IMPLICIT,
    FULLY_IMPLICIT_REDUCED,
    REDUCED,
    solve_coupled,
)
from azoth.eos.reference._mixture_state import reduced_parameters
from azoth.eos.reference.srk_cpa_statoil_anderson_phase import (
    srk_cpa_statoil_anderson_phase,
)
from azoth.eos.reference.srk_cpa_statoil_broyden_implicit_phase import (
    srk_cpa_statoil_broyden_implicit_phase,
)
from azoth.eos.reference.srk_cpa_statoil_fully_implicit_phase import (
    srk_cpa_statoil_fully_implicit_phase,
)
from azoth.eos.reference.srk_cpa_statoil_fully_implicit_reduced_phase import (
    srk_cpa_statoil_fully_implicit_reduced_phase,
)
from azoth.eos.reference.srk_cpa_statoil_phase import srk_cpa_statoil_phase
from azoth.eos.reference.srk_cpa_statoil_reduced_phase import (
    srk_cpa_statoil_reduced_phase,
)

SOLVERS = (
    srk_cpa_statoil_fully_implicit_phase,
    srk_cpa_statoil_broyden_implicit_phase,
    srk_cpa_statoil_fully_implicit_reduced_phase,
    srk_cpa_statoil_reduced_phase,
)


@pytest.mark.parametrize("solver", SOLVERS)
def test_coupled_solvers_match_the_capture(solver: Any) -> None:
    state = solver(["water", "methanol"], 356.0 * ureg.kelvin, 1.0 * ureg.bar, [0.6, 0.4], "liquid")
    assert state.z_factor == pytest.approx(0.0009409128237829594, rel=1.0e-9)
    assert state.h_res.magnitude == pytest.approx(-39247.985342422864, rel=1.0e-9)
    assert state.s_res.magnitude == pytest.approx(-109.47322094548481, rel=1.0e-9)


@pytest.mark.parametrize("solver", SOLVERS)
def test_coupled_solvers_equal_the_parent_models(solver: Any) -> None:
    components = ["water", "MEG"]
    state = solver(components, 300.0 * ureg.kelvin, 20.0 * ureg.bar, [0.5, 0.5], "liquid")
    statoil = srk_cpa_statoil_phase(
        components, 300.0 * ureg.kelvin, 20.0 * ureg.bar, [0.5, 0.5], "liquid"
    )
    mixing = srk_cpa_statoil_anderson_phase(
        components, 300.0 * ureg.kelvin, 20.0 * ureg.bar, [0.5, 0.5], "liquid"
    )
    assert state.z_factor == pytest.approx(statoil.z_factor, rel=1.0e-9)
    assert state.z_factor == pytest.approx(mixing.z_factor, rel=1.0e-9)
    assert state.h_res.magnitude == pytest.approx(statoil.h_res.magnitude, rel=1.0e-9)
    assert state.s_res.magnitude == pytest.approx(statoil.s_res.magnitude, rel=1.0e-9)


@pytest.mark.parametrize(
    "solver", (srk_cpa_statoil_fully_implicit_reduced_phase, srk_cpa_statoil_reduced_phase)
)
def test_pure_methanol_and_no_sites_take_the_parent_path(solver: Any) -> None:
    methanol = solver(["methanol"], 300.0 * ureg.kelvin, 10.0 * ureg.bar, [1.0], "liquid")
    statoil = srk_cpa_statoil_phase(
        ["methanol"], 300.0 * ureg.kelvin, 10.0 * ureg.bar, [1.0], "liquid"
    )
    assert methanol.z_factor == statoil.z_factor
    assert methanol.h_res.magnitude == statoil.h_res.magnitude

    gases = ["methane", "ethane"]
    state = solver(gases, 300.0 * ureg.kelvin, 50.0 * ureg.bar, [0.9, 0.1], "vapour")
    parent = srk_cpa_statoil_phase(
        gases, 300.0 * ureg.kelvin, 50.0 * ureg.bar, [0.9, 0.1], "vapour"
    )
    assert state.z_factor == parent.z_factor


def _statoil_reduced(names: list[str], t: float, p: float) -> Any:
    mixture = databank.from_names(names, eos="srk", associating=True)
    mixture = replace(mixture, rdf_form="chapman", cpa_alpha="statoil")
    return reduced_parameters(mixture, t, p), mixture.effective_kij(t)


def test_the_coupled_paths_are_distinguishable() -> None:
    reduced, kij = _statoil_reduced(["water", "methanol"], 356.0, 1.0e5)
    x = [0.6, 0.4]
    for variant in (FULLY_IMPLICIT, BROYDEN_IMPLICIT, FULLY_IMPLICIT_REDUCED, REDUCED):
        outcome = solve_coupled(reduced, kij, x, liquid=True, variant=variant)
        assert outcome.ran and outcome.z_factor is not None
        assert outcome.iterations > 0
        assert solve_coupled(reduced, kij, x, liquid=False, variant=variant).ran is False

    methanol, kij_methanol = _statoil_reduced(["methanol"], 300.0, 1.0e6)
    for variant in (FULLY_IMPLICIT, BROYDEN_IMPLICIT):
        assert solve_coupled(methanol, kij_methanol, [1.0], liquid=True, variant=variant).ran
    for variant in (FULLY_IMPLICIT_REDUCED, REDUCED):
        assert not solve_coupled(methanol, kij_methanol, [1.0], liquid=True, variant=variant).ran
