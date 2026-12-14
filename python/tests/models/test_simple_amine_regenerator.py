"""`process.simple_amine_regenerator`: both backends on the capture states and edge branches."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError

MODEL_ID = "process.simple_amine_regenerator"
SPEC = _models_gen.model(MODEL_ID)


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


def _close(actual: Any, expected: float, context: str, rel: float = 1e-12) -> None:
    assert actual.magnitude == pytest.approx(expected, rel=rel), context


def _standalone(backend: str, **overrides: Any) -> Any:
    kwargs: dict[str, Any] = {
        "rich_amine_components": ["co2", "water", "mdea"],
        "rich_amine_n": _q(100.0, "mol/s"),
        "rich_amine_z": [0.04, 0.78, 0.18],
        "rich_amine_p": _q(2.0e5, "Pa"),
        "rich_amine_t": _q(333.15, "K"),
        "amine_type": "MDEA",
        "amine_concentration_wt_pct": 50.0,
        "lean_loading_target": 0.02,
        "regeneration_efficiency": 0.95,
        "reboiler_temperature": _q(393.15, "K"),
        "condenser_temperature": _q(323.15, "K"),
        "stripping_steam_mol_ratio": 1.5,
    }
    kwargs.update(overrides)
    return _run(backend, **kwargs)


@pytest.mark.parametrize("backend", sorted(available()))
def test_standalone_pr_matches_the_capture(backend: str) -> None:
    result = _standalone(backend)
    assert result.rich_loading == pytest.approx(0.2222222222222222)
    assert result.lean_loading == pytest.approx(0.030111111111111127)
    _close(result.lean_amine_n, 96.542, "lean n")
    assert result.lean_amine_z == pytest.approx(
        (0.005614136852354418, 0.8079385138074621, 0.18644734934018353)
    )
    _close(result.lean_amine_p, 2.0e5, "lean p")
    _close(result.lean_amine_t, 393.15, "lean t")
    _close(result.lean_amine_h, -16559.002419661676, "lean h", rel=2e-4)
    _close(result.acid_gas_n, 3.8038, "acid n")
    assert result.acid_gas_z == pytest.approx((0.9090909090909091, 0.09090909090909091, 0.0))
    _close(result.acid_gas_t, 323.15, "acid t")
    _close(result.acid_gas_h, 108.7433405381569, "acid h", rel=2e-4)
    _close(result.desorption_duty, 161680.71111111113, "desorption")
    _close(result.sensible_duty, 849561.6527999999, "sensible")
    _close(result.stripping_duty, 211110.9, "stripping")
    _close(result.reboiler_duty, 1222353.263911111, "reboiler")
    _close(result.specific_reboiler_duty, 8031938.584276689, "specific")


@pytest.mark.parametrize("backend", sorted(available()))
def test_no_acid_and_no_amine_branches(backend: str) -> None:
    no_acid = _run(
        backend,
        rich_amine_components=["mdea", "water"],
        rich_amine_n=_q(50.0, "mol/s"),
        rich_amine_z=[0.50, 0.50],
        rich_amine_p=_q(1.0e6, "Pa"),
        rich_amine_t=_q(333.15, "K"),
    )
    assert no_acid.rich_loading == 0.0
    assert no_acid.lean_loading == 0.0
    assert no_acid.acid_gas_n is None
    assert no_acid.acid_gas_z is None
    assert no_acid.acid_gas_p is None
    assert no_acid.acid_gas_t is None
    assert no_acid.acid_gas_h is None
    assert no_acid.desorption_duty.magnitude == 0.0
    assert no_acid.sensible_duty.magnitude == 0.0
    assert no_acid.stripping_duty.magnitude == 0.0
    assert no_acid.reboiler_duty.magnitude == 0.0
    assert no_acid.specific_reboiler_duty.magnitude == 0.0
    _close(no_acid.lean_amine_h, -55581.952742968446, "lean h", rel=2e-4)

    no_amine = _run(
        backend,
        rich_amine_components=["co2", "h2s", "water"],
        rich_amine_n=_q(100.0, "mol/s"),
        rich_amine_z=[0.04, 0.01, 0.95],
        rich_amine_p=_q(2.0e5, "Pa"),
        rich_amine_t=_q(333.15, "K"),
    )
    assert no_amine.rich_loading == 0.0
    assert no_amine.lean_loading == 0.0
    _close(no_amine.acid_gas_n, 0.95, "acid n")
    assert no_amine.acid_gas_z == pytest.approx((0.0, 1.0, 0.0))
    assert no_amine.reboiler_duty.magnitude == 0.0

    zero_eff = _standalone(backend, regeneration_efficiency=0.0)
    assert zero_eff.acid_gas_n is None
    assert zero_eff.reboiler_duty.magnitude == 0.0
    assert zero_eff.lean_loading == pytest.approx(0.2222222222222222)


@pytest.mark.parametrize("backend", sorted(available()))
def test_heat_families_and_clamps(backend: str) -> None:
    expected = {
        "MEA": 288610.33777777775,
        "  mea-low  ": 288610.33777777775,
        "DEA": 244413.15,
        "dea-blend": 244413.15,
        "AMDEA": 175177.87833333336,
        " amdea2 ": 175177.87833333336,
        "MDEA": 169675.9111111111,
        "other": 169675.9111111111,
    }
    for label, duty in expected.items():
        result = _standalone(backend, amine_type=label, lean_loading_target=None)
        _close(result.desorption_duty, duty, label)
        _close(result.sensible_duty, 849561.6527999999, "sensible")
        _close(result.stripping_duty, 221550.44999999998, "stripping")

    clamped = _standalone(
        backend,
        amine_concentration_wt_pct=5.0,
        stripping_steam_mol_ratio=-1.0,
        lean_loading_target=-1.0,
        regeneration_efficiency=2.0,
    )
    at_low = _standalone(
        backend,
        amine_concentration_wt_pct=10.0,
        stripping_steam_mol_ratio=0.0,
        lean_loading_target=0.0,
        regeneration_efficiency=1.0,
    )
    _close(clamped.desorption_duty, at_low.desorption_duty.magnitude, "clamped desorption")
    assert clamped.stripping_duty.magnitude == pytest.approx(0.0)
    assert clamped.lean_loading == pytest.approx(at_low.lean_loading)


@pytest.mark.parametrize("backend", sorted(available()))
def test_groups_and_malformed_inputs_are_refused(backend: str) -> None:
    refused = [
        {
            "rich_amine_components": [],
            "rich_amine_n": _q(100.0, "mol/s"),
            "rich_amine_z": [0.04, 0.78, 0.18],
            "rich_amine_p": _q(2.0e5, "Pa"),
            "rich_amine_t": _q(333.15, "K"),
        },
        {
            "rich_amine_components": ["co2", "water", "mdea"],
            "rich_amine_n": _q(100.0, "mol/s"),
            "rich_amine_z": [0.5, 0.5],
            "rich_amine_p": _q(2.0e5, "Pa"),
            "rich_amine_t": _q(333.15, "K"),
        },
        {
            "rich_amine_components": ["co2", "water", "mdea"],
            "rich_amine_n": _q(float("nan"), "mol/s"),
            "rich_amine_z": [0.04, 0.78, 0.18],
            "rich_amine_p": _q(2.0e5, "Pa"),
            "rich_amine_t": _q(333.15, "K"),
        },
        {
            "rich_amine_components": ["co2", "water", "mdea"],
            "rich_amine_n": _q(100.0, "mol/s"),
            "rich_amine_z": [0.04, 0.78, 0.18],
            "rich_amine_p": _q(0.0, "Pa"),
            "rich_amine_t": _q(333.15, "K"),
        },
        {
            "rich_amine_components": ["co2", "water", "mdea"],
            "rich_amine_n": _q(100.0, "mol/s"),
            "rich_amine_z": [0.04, 0.78, 0.18],
            "rich_amine_p": _q(2.0e5, "Pa"),
            "rich_amine_t": _q(0.0, "K"),
        },
    ]
    for kwargs in refused:
        with pytest.raises(AzothError):
            _run(backend, **kwargs)
