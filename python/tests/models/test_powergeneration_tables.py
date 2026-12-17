"""The power-generation lookups against their captured tables."""

from __future__ import annotations

import inspect
from collections.abc import Callable
from typing import Any

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError
from azoth.process import co2_tax_schedule, gas_turbine_best_fit, gas_turbine_catalog

Q = ureg.Quantity


def test_the_public_wrappers_take_every_declared_input() -> None:
    functions: list[tuple[Callable[..., Any], str]] = [
        (gas_turbine_catalog, "process.gas_turbine_catalog"),
        (gas_turbine_best_fit, "process.gas_turbine_best_fit"),
        (co2_tax_schedule, "process.co2_tax_schedule"),
    ]
    for function, model_id in functions:
        declared = set(_models_gen.model(model_id)["inputs"])
        accepted = set(inspect.signature(function).parameters)
        assert accepted == declared, (model_id, sorted(declared - accepted))


@pytest.mark.parametrize("backend", sorted(available()))
def test_catalog_entries_match_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = gas_turbine_catalog("LM2500")
        assert result.model == "LM2500"
        assert result.turbine_type == "AERODERIVATIVE"
        assert result.rated_power.to("W").magnitude == pytest.approx(22400000.0, rel=1e-12)
        assert result.rated_power_mw.to("MW").magnitude == pytest.approx(22.4, rel=1e-12)
        assert result.heat_rate_kj_per_kwh == pytest.approx(9700.0, rel=1e-12)
        assert result.iso_efficiency == pytest.approx(0.3711340206185567, rel=1e-12)
        assert result.exhaust_flow.to("kg/s").magnitude == pytest.approx(70.5, rel=1e-12)
        assert result.exhaust_temperature.to("K").magnitude == pytest.approx(818.15, rel=1e-12)
        assert result.nox_ppm_dle == pytest.approx(25.0, rel=1e-12)
        assert result.mass.to("t").magnitude == pytest.approx(4.6, rel=1e-12)
        assert result.description == "Aeroderivative 22 MW single-shaft"


@pytest.mark.parametrize("backend", sorted(available()))
def test_catalog_names_normalise_and_refuse_unknowns(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        for name in ["lm2500", "  LM2500  "]:
            assert gas_turbine_catalog(name).model == "LM2500"
        assert gas_turbine_catalog("LM2500PLUS G4").model == "LM2500PLUS_G4"
        assert gas_turbine_catalog("lm2500plus-g4").model == "LM2500PLUS_G4"
        for name in ["", "   ", "NOT_A_TURBINE"]:
            with pytest.raises(InvalidInputError):
                gas_turbine_catalog(name)


@pytest.mark.parametrize("backend", sorted(available()))
def test_best_fit_boundaries_and_fallback(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        assert gas_turbine_best_fit(Q(22400000.0, "W"), 1.0, False).model == "LM2500"
        assert gas_turbine_best_fit(Q(22400001.0, "W"), 1.0, False).model == "LM2500PLUS_G4"
        assert gas_turbine_best_fit(Q(2300000.0, "W"), 1.0, False).model == "CENTAUR_50"
        assert gas_turbine_best_fit(Q(87000001.0, "W"), 1.0, True).model == "GE_6F_03"
        assert gas_turbine_best_fit(Q(0.0, "W"), 1.0, True).model == "GE_6F_03"
        with pytest.raises(InvalidInputError):
            gas_turbine_best_fit(Q(87000001.0, "W"), 1.0, False)
        with pytest.raises(InvalidInputError):
            gas_turbine_best_fit(Q(0.0, "W"), 1.0, False)


@pytest.mark.parametrize("backend", sorted(available()))
def test_co2_tax_schedule_interpolates_and_holds(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        for year, expected in [
            (2018.0, 714.0),
            (2020.0, 714.0),
            (2030.0, 3150.0),
            (2031.0, 3220.0),
            (2040.0, 3850.0),
            (2042.0, 3850.0),
        ]:
            assert co2_tax_schedule(year).total_nok_per_tonne == pytest.approx(expected, rel=1e-12)
        for year in [2030.5, float("nan"), float("inf")]:
            with pytest.raises(InvalidInputError):
                co2_tax_schedule(year)
