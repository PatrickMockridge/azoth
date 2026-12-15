"""`reactions.amine_electrolyte_speciation`: closed MDEA/CO2/water speciation."""

from __future__ import annotations

from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError
from azoth.reactions import amine_electrolyte_speciation

MODEL_ID = "reactions.amine_electrolyte_speciation"
SPEC = _models_gen.model(MODEL_ID)


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


@pytest.mark.parametrize("backend", sorted(available()))
def test_cases_match_their_capture_and_balances(backend: str) -> None:
    for case in SPEC["cases"]:
        kwargs = h.model_kwargs(SPEC, case["inputs"])
        result = _run(backend, **kwargs)
        expected = case["expected"]
        for name in ("amounts", "mole_fractions"):
            actual = getattr(result, name)
            assert len(actual) == len(expected[name]), case["id"]
            for got, want in zip(actual, expected[name], strict=True):
                magnitude = got.magnitude if hasattr(got, "magnitude") else got
                assert magnitude == pytest.approx(want, rel=float(case["tolerance"]), abs=0.0), (
                    f"{case['id']} {name}"
                )
        assert result.ph == pytest.approx(expected["ph"], rel=float(case["tolerance"]), abs=1e-8)
        assert result.net_charge_moles.magnitude == pytest.approx(0.0, abs=1e-8)
        assert result.max_element_residual.magnitude == pytest.approx(0.0, abs=1e-8)
        assert result.max_reaction_log_residual <= 2e-6
        assert len(result.activity_coefficients) == len(result.amounts)


@pytest.mark.parametrize("backend", sorted(available()))
def test_unloaded_initial_slate_reaches_the_captured_state(backend: str) -> None:
    result = _run(
        backend,
        components=["water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--", "CO2"],
        moles=[
            _q(0.86867140513942040, "mol"),
            _q(0.13132859486057957, "mol"),
            _q(1.0e-20, "mol"),
            _q(1.0e-20, "mol"),
            _q(1.0e-20, "mol"),
            _q(1.0e-20, "mol"),
            _q(1.0e-20, "mol"),
            _q(1.0e-10, "mol"),
        ],
        T=_q(313.15, "K"),
        P=_q(101325.0, "Pa"),
    )
    assert result.ph == pytest.approx(10.953449103546841, rel=1e-5)
    assert result.amounts[0].magnitude == pytest.approx(0.8686698146091332, rel=1e-10)
    assert result.amounts[1].magnitude == pytest.approx(0.13132840245969982, rel=1e-10)
    assert result.iterations >= 2


def test_refusals() -> None:
    with pytest.raises(InvalidInputError, match="closed MDEA/CO2/water"):
        amine_electrolyte_speciation(
            ["CO2", "water", "MEA", "MEA+", "H3O+", "OH-", "HCO3-", "CO3--"],
            [_q(1e-12, "mol")] * 8,
            _q(313.15, "K"),
            _q(101325.0, "Pa"),
        )
    with pytest.raises(InvalidInputError, match="amount 0"):
        amine_electrolyte_speciation(
            ["CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"],
            [_q(0.0, "mol")] + [_q(1e-12, "mol")] * 7,
            _q(313.15, "K"),
            _q(101325.0, "Pa"),
        )
    with pytest.raises(InvalidInputError):
        amine_electrolyte_speciation(
            ["CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"],
            [_q(1e-12, "mol")] * 7,
            _q(313.15, "K"),
            _q(101325.0, "Pa"),
        )
    with pytest.raises(AzothError):
        amine_electrolyte_speciation(
            ["CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--"],
            [_q(1e-12, "mol")] * 8,
            _q(0.0, "K"),
            _q(101325.0, "Pa"),
        )
