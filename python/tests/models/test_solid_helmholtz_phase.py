"""`eos.solid_helmholtz_phase`: the solid Helmholtz system state against the capture."""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import solid_helmholtz_phase

Q = ureg.Quantity
MODEL_ID = "eos.solid_helmholtz_phase"
SPEC = _models_gen.model(MODEL_ID)


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(solid_helmholtz_phase).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_argon_and_parahydrogen_cases(backend: str) -> None:
    for case in SPEC["cases"]:
        with use_backend(backend):  # type: ignore[arg-type]
            result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
        tolerance = float(case["tolerance"])
        for field, value in [
            ("molar_volume", result.molar_volume.to("m**3/mol").magnitude),
            ("density", result.density.to("kg/m**3").magnitude),
            ("z_factor", result.z_factor),
            ("helmholtz_energy", result.helmholtz_energy.to("J/mol").magnitude),
            ("internal_energy", result.internal_energy.to("J/mol").magnitude),
            ("entropy", result.entropy.to("J/(mol*K)").magnitude),
            ("enthalpy", result.enthalpy.to("J/mol").magnitude),
            ("gibbs_energy", result.gibbs_energy.to("J/mol").magnitude),
            ("cp", result.cp.to("J/(mol*K)").magnitude),
            ("cv", result.cv.to("J/(mol*K)").magnitude),
            ("ln_fugacity_coefficient", result.ln_fugacity_coefficient),
            ("fugacity_coefficient", result.fugacity_coefficient),
            ("chemical_potential", result.chemical_potential.to("J/mol").magnitude),
        ]:
            if field in case["expected"]:
                assert value == pytest.approx(case["expected"][field], rel=tolerance), (
                    f"{case['id']} {field}"
                )


def test_a_second_component_and_an_unknown_equation_are_refused() -> None:
    with pytest.raises(InvalidInputError):
        solid_helmholtz_phase(["argon", "methane"], "argon", Q(70.0, "K"), Q(1.0e6, "Pa"))
    with pytest.raises(InvalidInputError):
        solid_helmholtz_phase(["argon"], "water", Q(70.0, "K"), Q(1.0e6, "Pa"))
