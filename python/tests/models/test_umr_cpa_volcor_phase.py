"""`eos.umr_cpa_volcor_phase`: the translated UMR-CPA state against the capture."""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen
from azoth._dispatch import available, resolve
from azoth.eos import umr_cpa_volcor_phase

MODEL_ID = "eos.umr_cpa_volcor_phase"
SPEC = _models_gen.model(MODEL_ID)


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(umr_cpa_volcor_phase).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_methane_ethane_case(backend: str) -> None:
    from azoth._dispatch import use_backend

    with use_backend(backend):  # type: ignore[arg-type]
        result = resolve(MODEL_ID)(
            **h.model_kwargs(SPEC, _case("methane_ethane_gas_at_300_k_50_bar")["inputs"])
        )
    assert result.z_factor == pytest.approx(0.8352886352464935, rel=1e-9)
    assert result.translation.to("m**3/mol").magnitude == pytest.approx(
        -5.334433398900508e-06, rel=1e-9
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_zero_translation_branch(backend: str) -> None:
    from azoth._dispatch import use_backend

    with use_backend(backend):  # type: ignore[arg-type]
        result = resolve(MODEL_ID)(
            **h.model_kwargs(SPEC, _case("methanol_water_liquid_at_300_k_1_bar")["inputs"])
        )
    assert result.z_factor == pytest.approx(0.001131459436967958, rel=1e-9)
    assert result.translation.to("m**3/mol").magnitude == pytest.approx(
        -1.820036349305736e-07, rel=1e-9
    )
