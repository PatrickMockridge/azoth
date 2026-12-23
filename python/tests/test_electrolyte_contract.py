"""The Python mirror of the reactive-electrolyte reference contract."""

from __future__ import annotations

import math

import pytest

from azoth.closure import RefusalCode, SolveError, SolverOptions
from azoth.reactions.electrolyte_contract import (
    ContractFailure,
    FurstElectrolyteModel,
    IdealElectrolyteModel,
    PhaseKind,
    ReactiveTpProblem,
    reactive_stability,
    verify_reported_state,
)
from azoth.reactions.electrolyte_contract_reference import MOLAR_GAS_CONSTANT


def test_an_ideal_electrolyte_single_phase_reproduces_its_feed() -> None:
    components = ("water", "Na+", "Cl-")
    feed = (10.0, 0.1, 0.1)
    problem = ReactiveTpProblem.build(
        IdealElectrolyteModel(),
        components,
        feed,
        300.0,
        1.0e5,
        (PhaseKind.AQUEOUS,),
    )
    state = problem.solve((1.0,), SolverOptions())
    assert state.certificate.diagnostics.dof == 0
    assert state.element_residual_max < 1.0e-8
    assert state.charge_residual is not None
    assert state.charge_residual < 1.0e-8
    assert state.phases[0].moles == pytest.approx(feed, abs=1.0e-7)
    verify_reported_state(problem, state)


def test_an_ideal_water_reaction_is_certified() -> None:
    components = ("water", "H+", "OH-")
    feed = (10.0, 1.0e-7, 1.0e-7)
    problem = ReactiveTpProblem.build(
        IdealElectrolyteModel(),
        components,
        feed,
        300.0,
        1.0e5,
        (PhaseKind.AQUEOUS,),
    )
    state = problem.solve((1.0,), SolverOptions())
    assert state.certificate.diagnostics.dof == 0
    assert state.element_residual_max < 1.0e-7
    assert state.charge_residual is not None
    assert state.charge_residual < 1.0e-7
    verify_reported_state(problem, state)


def _furst_components() -> tuple[str, ...]:
    return ("methane", "CO2", "water", "Na+", "Cl-")


def test_the_furst_phase_state_is_complete_and_consistent() -> None:
    model = FurstElectrolyteModel()
    components = _furst_components()
    state = model.phase_state(
        PhaseKind.AQUEOUS,
        components,
        303.15,
        14.0e5,
        (0.01, 0.01, 0.93, 0.025, 0.025),
    )
    assert len(state.ln_phi) == len(components)
    assert state.z_factor > 0.0
    assert state.h_departure_rt is not None
    assert state.s_departure_r is not None
    assert state.cp_departure_r is None
    volume = state.z_factor * MOLAR_GAS_CONSTANT * 303.15 / 14.0e5
    assert state.molar_volume == pytest.approx(volume, rel=1.0e-12)
    gas = model.phase_state(
        PhaseKind.GAS,
        components,
        303.15,
        14.0e5,
        (0.8, 0.06, 0.14, 0.0, 0.0),
    )
    assert len(gas.ln_phi) == len(components)
    assert gas.z_factor > 0.0


def test_furst_two_phase_electrolyte_is_certified_and_stable() -> None:
    components = _furst_components()
    feed = (7.0, 0.5, 2.3, 0.1, 0.1)
    problem = ReactiveTpProblem.build(
        FurstElectrolyteModel(),
        components,
        feed,
        303.15,
        14.0e5,
        (PhaseKind.GAS, PhaseKind.AQUEOUS),
    )
    gas = (6.9, 0.48, 0.05, 0.0, 0.0)
    aqueous = (0.1, 0.02, 2.25, 0.1, 0.1)
    initial = problem.initial_state_from_amounts((gas, aqueous))
    state = problem.solve_from_state(initial, SolverOptions())
    assert state.certificate.diagnostics.dof == 0
    assert state.element_residual_max < 1.0e-6
    assert state.charge_residual is not None
    assert state.charge_residual < 1.0e-6
    assert len(state.phases) == 2
    assert math.isclose(sum(row.phase_fraction for row in state.phases), 1.0, abs_tol=1.0e-9)
    assert state.phases[0].composition[3] == 0.0
    assert state.phases[0].composition[4] == 0.0
    verify_reported_state(problem, state)
    for index, phase in enumerate((PhaseKind.GAS, PhaseKind.AQUEOUS)):
        report = reactive_stability(
            problem,
            state,
            phase,
            seeds=(state.phases[index].composition,),
            options=SolverOptions(),
        )
        assert not report.unstable
        assert report.minimum_tpd is not None
        assert report.minimum_tpd > -1.0e-8


def test_an_aqueous_state_unstable_to_gas_is_reported_by_the_trial() -> None:
    components = _furst_components()
    feed = (7.0, 0.5, 2.3, 0.1, 0.1)
    problem = ReactiveTpProblem.build(
        FurstElectrolyteModel(),
        components,
        feed,
        303.15,
        14.0e5,
        (PhaseKind.AQUEOUS,),
    )
    state = problem.solve((1.0,), SolverOptions())
    report = reactive_stability(
        problem,
        state,
        PhaseKind.GAS,
        seeds=None,
        options=SolverOptions(),
    )
    assert report.unstable
    assert report.minimum_tpd is not None
    assert report.minimum_tpd < 0.0
    best = report.trials[0]
    assert best.composition[3] == 0.0
    assert best.composition[4] == 0.0
    assert best.certificate.diagnostics.dof == 0


def test_the_full_trace_brine_is_refused_at_its_near_singular_charge_mode() -> None:
    components = (
        "methane",
        "CO2",
        "water",
        "Na+",
        "Cl-",
        "OH-",
        "H3O+",
        "HCO3-",
        "CO3--",
    )
    feed = (
        7.0,
        0.5,
        2.3,
        0.1,
        0.1,
        1.0e-10,
        1.0e-10,
        1.0e-10,
        1.0e-10,
    )
    problem = ReactiveTpProblem.build(
        FurstElectrolyteModel(),
        components,
        feed,
        303.15,
        14.0e5,
        (PhaseKind.GAS, PhaseKind.AQUEOUS),
    )
    gas = (6.99, 0.49, 0.005, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    aqueous = (
        0.01,
        0.01,
        2.295,
        0.1,
        0.1,
        1.0e-10,
        1.0e-10,
        1.0e-10,
        1.0e-10,
    )
    initial = problem.initial_state_from_amounts((gas, aqueous))
    with pytest.raises(ContractFailure) as caught:
        problem.solve_from_state(initial, SolverOptions())
    solve_error = caught.value.solve_error
    assert isinstance(solve_error, SolveError)
    refusal = solve_error.refusal
    assert refusal is not None
    assert refusal.code is RefusalCode.DEGREE_OF_FREEDOM_MISMATCH
    assert refusal.diagnostics is not None
    assert refusal.diagnostics.dof == 1
    assert refusal.diagnostics.scaled_residual_max < 1.0e-8
    assert refusal.diagnostics.singular_values[-1] < 1.0e-11
