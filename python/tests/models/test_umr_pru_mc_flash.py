"""`eos.umr_pru_mc_flash`: the phase fractions the case pins only by count.

The phase order is the solver's and is not promised, so the fractions are compared as a
sorted multiset, as the Rust integration test does.
"""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.eos import umr_pru_mc_flash

MODEL_ID = "eos.umr_pru_mc_flash"
SPEC = _models_gen.model(MODEL_ID)

Q = ureg.Quantity


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(umr_pru_mc_flash).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_dry_condensate_fractions(backend: str) -> None:
    result = _run(_case("dry_condensate_at_minus_30_c_21_bara"), backend)
    assert result.phase_count == 2
    assert sorted(result.phase_fractions) == pytest.approx(
        sorted([0.7057926104488853, 0.2942073893912517]), rel=1e-6
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_liquid_mercury_feed_fractions(backend: str) -> None:
    result = _run(_case("liquid_mercury_feed_at_20_c_21_bara"), backend)
    assert result.phase_count == 3
    assert sorted(result.phase_fractions) == pytest.approx(
        sorted([0.6606201085682749, 0.180578220469458, 0.1588016709622671]), rel=1e-6
    )
