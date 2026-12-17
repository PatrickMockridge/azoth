"""``eos.classic_t_phase``: the classic-T mixing rule against the capture."""

from __future__ import annotations

import inspect
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import classic_t_phase

MODEL_ID = "eos.classic_t_phase"
SPEC = _models_gen.model(MODEL_ID)
Q = ureg.Quantity


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(classic_t_phase).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_every_case_in_the_spec(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        for case in SPEC["cases"]:
            result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
            expected = case["expected"]
            assert result.z_factor == pytest.approx(expected["z_factor"], rel=1e-9)
            for got, want in zip(result.ln_phi, expected["ln_phi"], strict=True):
                assert got == pytest.approx(want, rel=1e-9)
            assert result.h_res.to("J/mol").magnitude == pytest.approx(expected["h_res"], rel=1e-9)
            assert result.s_res.to("J/(mol*K)").magnitude == pytest.approx(
                expected["s_res"], rel=1e-9
            )
            assert result.cp_res.to("J/(mol*K)").magnitude == pytest.approx(
                expected["cp_res"], rel=1e-9
            )
            assert result.molar_volume.to("m**3/mol").magnitude == pytest.approx(
                expected["molar_volume"], rel=1e-9
            )


@pytest.mark.parametrize("backend", sorted(available()))
def test_zero_slope_matches_the_plain_phase(backend: str) -> None:
    case = _case("pr_relative_methane_ethane_gas")
    with use_backend(backend):  # type: ignore[arg-type]
        classic = resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))
        plain = resolve("eos.pr_lee_kesler_phase")(
            components=case["inputs"]["components"],
            T=Q(case["inputs"]["T"], "K"),
            P=Q(case["inputs"]["P"], "Pa"),
            x=case["inputs"]["x"],
            compressed_phase=case["inputs"]["compressed_phase"],
        )
    assert classic.z_factor == pytest.approx(plain.z_factor, rel=1e-12)
    assert classic.h_res.to("J/mol").magnitude == pytest.approx(
        plain.h_res.to("J/mol").magnitude, rel=1e-12
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_unknown_cubic_and_form_are_refused(backend: str) -> None:
    with use_backend(backend), pytest.raises(InvalidInputError):  # type: ignore[arg-type]
        resolve(MODEL_ID)(
            components=["methane", "ethane"],
            T=Q(300.0, "K"),
            P=Q(5.0e6, "Pa"),
            x=[0.7, 0.3],
            cubic="rk",
            form="relative_temperature",
            compressed_phase="vapour",
        )
    with use_backend(backend), pytest.raises(InvalidInputError):  # type: ignore[arg-type]
        resolve(MODEL_ID)(
            components=["methane", "ethane"],
            T=Q(300.0, "K"),
            P=Q(5.0e6, "Pa"),
            x=[0.7, 0.3],
            cubic="srk",
            form="plain",
            compressed_phase="vapour",
        )
