"""`eos.umr_pru_mc_new_flash`: the term-19 UMR-PRU-MC phase split."""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import umr_pru_mc_new_flash

Q = ureg.Quantity

MODEL_ID = "eos.umr_pru_mc_new_flash"
SPEC = _models_gen.model(MODEL_ID)


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(umr_pru_mc_new_flash).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_water_methane_split(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = resolve(MODEL_ID)(
            **h.model_kwargs(SPEC, _case("water_methane_at_298_k_50_bar")["inputs"])
        )
    assert result.phase_count == 2
    assert sorted(result.phase_fractions) == pytest.approx(
        sorted([0.9008736844980103, 0.09912631550198969]), rel=1e-6
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_glycol_is_refused(backend: str) -> None:
    with use_backend(backend), pytest.raises(InvalidInputError):  # type: ignore[arg-type]
        resolve(MODEL_ID)(
            components=["TEG", "water"],
            T=Q(320.0, "K"),
            P=Q(1.0e5, "Pa"),
            z=[0.5, 0.5],
        )
