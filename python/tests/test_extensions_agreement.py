"""Rust and Python agree on the explicit-extension closure and electrolyte fixtures.

The closure contract and the reactive-electrolyte contract are written twice. These
tests run the same small fixtures through the compiled Rust probes and the Python
mirrors, and compare their certified numbers and their extension provenance. The
probes are introspection hooks, not registered calculation ids.
"""

from __future__ import annotations

import importlib
import json
from collections.abc import Sequence
from types import ModuleType

import pytest

from azoth.closure import (
    ClosureDeclaration,
    Equation,
    Residual,
    SolverOptions,
    SystemEvaluation,
    Variable,
    solve,
)
from azoth.reactions.electrolyte_contract import (
    FurstElectrolyteModel,
    IdealElectrolyteModel,
    PhaseKind,
    ReactiveTpProblem,
    ReactiveTpState,
    reactive_stability,
)

pytestmark = pytest.mark.requires_rust


def _extension() -> ModuleType:
    return importlib.import_module("azoth._core")


class _Nonlinear:
    def evaluate(
        self,
        x: Sequence[float],
        parameters: Sequence[float],
        active: Sequence[bool],
    ) -> SystemEvaluation:
        return SystemEvaluation(
            residuals=(
                Residual(x[0] * x[0] + x[1] * x[1] - 1.0, "1"),
                Residual(x[0] - x[1], "1"),
            ),
            jacobian=((2.0 * x[0], 2.0 * x[1]), (1.0, -1.0)),
        )


def _furst_components() -> tuple[str, ...]:
    return ("methane", "CO2", "water", "Na+", "Cl-")


def test_the_closure_solver_agrees_across_languages() -> None:
    record = json.loads(_extension().closure_probe())
    declaration = ClosureDeclaration(
        name="solver-fixture",
        variables=(Variable("x0", "1", 1.0), Variable("x1", "1", 1.0)),
        equations=(Equation("F0", "1", 1.0), Equation("F1", "1", 1.0)),
    )
    solved = solve(declaration, _Nonlinear(), (0.8, 0.9), ())
    assert record["x"] == pytest.approx(solved.x, rel=1.0e-12, abs=1.0e-12)
    assert record["iterations"] == solved.iterations
    assert record["dof"] == solved.certificate.diagnostics.dof
    assert record["rank_equations"] == solved.certificate.diagnostics.rank_equations
    assert record["scaled_residual_max"] == pytest.approx(
        solved.certificate.diagnostics.scaled_residual_max, abs=1.0e-14
    )
    assert record["condition_number"] == pytest.approx(
        solved.certificate.diagnostics.condition_number, rel=1.0e-12
    )
    assert record["provenance"] == {
        "kind": "application-extension",
        "port_status": "not a NeqSim port; not a registered azoth calculation",
        "extension_record": "specs/extensions/closure.toml",
    }
    assert solved.certificate.provenance["extension_record"] == "specs/extensions/closure.toml"


def _assert_tp_state_agrees(record: dict[str, object], state: ReactiveTpState) -> None:
    assert record["model_name"] == state.model_name
    assert record["element_residual_max"] == pytest.approx(
        state.element_residual_max,
        rel=1.0e-8,
        abs=1.0e-10,
    )
    if state.charge_residual is None:
        assert record["charge_residual"] is None
    else:
        assert record["charge_residual"] == pytest.approx(
            state.charge_residual,
            rel=1.0e-8,
            abs=1.0e-10,
        )
    assert record["gibbs_energy_rt"] == pytest.approx(
        state.gibbs_energy_rt,
        rel=1.0e-9,
        abs=1.0e-9,
    )
    assert record["dof"] == state.certificate.diagnostics.dof
    phases = record["phases"]
    assert isinstance(phases, list)
    assert len(phases) == len(state.phases)
    for serialized, row in zip(phases, state.phases, strict=True):
        assert serialized["label"] == row.label
        assert serialized["phase_fraction"] == pytest.approx(row.phase_fraction, abs=1.0e-8)
        assert serialized["moles"] == pytest.approx(row.moles, rel=1.0e-8, abs=1.0e-10)
        assert serialized["composition"] == pytest.approx(row.composition, rel=1.0e-8, abs=1.0e-10)
        assert serialized["z_factor"] == pytest.approx(row.state.z_factor, rel=1.0e-9)
        assert serialized["ln_phi"] == pytest.approx(row.state.ln_phi, rel=1.0e-8, abs=1.0e-8)
        assert serialized["molar_volume"] == pytest.approx(row.state.molar_volume, rel=1.0e-10)
        assert serialized["h_departure_rt"] == pytest.approx(
            row.state.h_departure_rt, rel=1.0e-8, abs=1.0e-10
        )
        assert serialized["s_departure_r"] == pytest.approx(
            row.state.s_departure_r, rel=1.0e-8, abs=1.0e-10
        )
    assert record["provenance"] == {
        "kind": "application-extension",
        "port_status": "not a NeqSim port; not a registered azoth calculation",
        "extension_record": "specs/extensions/electrolyte_contract.toml",
    }


@pytest.mark.parametrize(
    ("case", "components", "feed"),
    [
        ("ideal_single_phase", ("water", "Na+", "Cl-"), (10.0, 0.1, 0.1)),
        ("ideal_water_reaction", ("water", "H+", "OH-"), (10.0, 1.0e-7, 1.0e-7)),
    ],
)
def test_the_ideal_reactive_tp_states_agree(
    case: str, components: tuple[str, ...], feed: tuple[float, ...]
) -> None:
    record = json.loads(_extension().electrolyte_probe(case))
    problem = ReactiveTpProblem.build(
        IdealElectrolyteModel(), components, feed, 300.0, 1.0e5, (PhaseKind.AQUEOUS,)
    )
    state = problem.solve((1.0,), SolverOptions())
    _assert_tp_state_agrees(record, state)


def test_the_furst_phase_states_agree() -> None:
    record = json.loads(_extension().electrolyte_probe("furst_phase_state"))
    model = FurstElectrolyteModel()
    state = model.phase_state(
        PhaseKind.AQUEOUS,
        _furst_components(),
        303.15,
        14.0e5,
        (0.01, 0.01, 0.93, 0.025, 0.025),
    )
    assert record["ln_phi"] == pytest.approx(state.ln_phi, rel=1.0e-8, abs=1.0e-8)
    assert record["z_factor"] == pytest.approx(state.z_factor, rel=1.0e-9)
    assert record["molar_volume"] == pytest.approx(state.molar_volume, rel=1.0e-10)
    assert record["h_departure_rt"] == pytest.approx(state.h_departure_rt, rel=1.0e-8)
    assert record["s_departure_r"] == pytest.approx(state.s_departure_r, rel=1.0e-8)


def test_the_furst_two_phase_state_and_stability_agree() -> None:
    record = json.loads(_extension().electrolyte_probe("furst_two_phase"))
    components = _furst_components()
    feed = (7.0, 0.5, 2.3, 0.1, 0.1)
    model = FurstElectrolyteModel()
    problem = ReactiveTpProblem.build(
        model, components, feed, 303.15, 14.0e5, (PhaseKind.GAS, PhaseKind.AQUEOUS)
    )
    gas = (6.9, 0.48, 0.05, 0.0, 0.0)
    aqueous = (0.1, 0.02, 2.25, 0.1, 0.1)
    initial = problem.initial_state_from_amounts((gas, aqueous))
    state = problem.solve_from_state(initial, SolverOptions())
    _assert_tp_state_agrees(record, state)
    stability = record["stability"]
    assert isinstance(stability, list)
    for entry, phase, row in zip(
        stability,
        (PhaseKind.GAS, PhaseKind.AQUEOUS),
        state.phases,
        strict=True,
    ):
        report = reactive_stability(
            problem, state, phase, seeds=(row.composition,), options=SolverOptions()
        )
        assert entry["phase"] == phase.label
        assert entry["unstable"] == report.unstable
        assert entry["minimum_tpd"] == pytest.approx(report.minimum_tpd, abs=1.0e-10)
