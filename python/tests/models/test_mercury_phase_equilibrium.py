"""`eos.mercury_phase_equilibrium`: the scalars and vectors a case cannot all pin.

The spec's cases pin the order-independent scalars. These tests hold the phase vectors by
label - the phase order is the reference flash's and is not promised - and the refusals the
class makes.
"""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import mercury_phase_equilibrium

MODEL_ID = "eos.mercury_phase_equilibrium"
SPEC = _models_gen.model(MODEL_ID)

Q = ureg.Quantity


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def _phase(result: Any, kind: str) -> int:
    return int(result.phase_kinds.index(kind))


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(mercury_phase_equilibrium).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_dry_condensate_vectors(backend: str) -> None:
    result = _run(_case("dry_condensate_at_minus_30_c_21_bara"), backend)
    assert result.phase_count == 2
    assert result.free_mercury_state == "none"
    gas = _phase(result, "gas")
    oil = _phase(result, "oil")
    assert result.phase_fractions[gas] == pytest.approx(0.7057926107021370, rel=1e-6)
    assert result.phase_fractions[oil] == pytest.approx(0.2942073892978631, rel=1e-6)
    assert result.phase_mercury_mole_fractions[gas] == pytest.approx(
        1.5618626769053177e-10, rel=1e-6
    )
    assert result.phase_mercury_mole_fractions[oil] == pytest.approx(
        6.4232407312409560e-9, rel=1e-6
    )
    assert result.pure_mercury_fugacity.to("Pa").magnitude == pytest.approx(
        9.32479663148338e-4, rel=1e-6
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_liquid_mercury_phase_with_its_concentrations(backend: str) -> None:
    result = _run(_case("liquid_mercury_at_20_c_21_bara"), backend)
    assert result.free_mercury_state == "liquid"
    assert result.free_mercury_moles.to("mol").magnitude == pytest.approx(
        0.00999971561017252, rel=1e-6
    )
    assert result.free_mercury_moles.to("mol").magnitude + result.dissolved_mercury_moles.to(
        "mol"
    ).magnitude == pytest.approx(result.feed_mercury_moles.to("mol").magnitude, rel=1e-12)
    gas = _phase(result, "gas")
    assert result.phase_mercury_ug_sm3[gas] == pytest.approx(888.2918825205356, rel=1e-6)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_solid_mercury_below_the_melting_point(backend: str) -> None:
    result = _run(_case("solid_mercury_at_minus_50_c_30_bara"), backend)
    assert result.free_mercury_state == "solid"
    gas = _phase(result, "gas")
    assert result.phase_mercury_mole_fractions[gas] == pytest.approx(
        3.3500391559956975e-11, rel=1e-6
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_fluid_without_mercury_is_refused(backend: str) -> None:
    with use_backend(backend), pytest.raises(InvalidInputError):  # type: ignore[arg-type]
        resolve(MODEL_ID)(
            components=["methane"],
            eos="umr_pru_mc",
            T=Q(300.0, "K"),
            P=Q(1.0e6, "Pa"),
            z=[1.0],
        )


@pytest.mark.parametrize("backend", sorted(available()))
def test_an_unknown_eos_is_refused(backend: str) -> None:
    with use_backend(backend), pytest.raises(InvalidInputError):  # type: ignore[arg-type]
        resolve(MODEL_ID)(
            components=["methane", "mercury"],
            eos="not-a-fluid",
            T=Q(300.0, "K"),
            P=Q(1.0e6, "Pa"),
            z=[0.999999, 1.0e-6],
        )
