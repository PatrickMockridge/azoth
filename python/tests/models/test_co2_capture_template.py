"""`process.co2_capture_template`: both backends on the capture rows and edge branches."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError, OutOfRangeError

MODEL_ID = "process.co2_capture_template"
SPEC = _models_gen.model(MODEL_ID)


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


def _close(actual: Any, expected: float, context: str, rel: float = 1e-12) -> None:
    assert actual.magnitude == pytest.approx(expected, rel=rel), context


def _circulation(**overrides: Any) -> dict[str, Any]:
    kwargs: dict[str, Any] = {
        "feed_components": ["nitrogen", "co2"],
        "feed_z": [0.80, 0.20],
        "gas_flow_rate": _q(27.77777777777778, "kg/s"),
        "amine_mass_fraction": 0.45,
        "co2_removal_target": 0.90,
    }
    kwargs.update(overrides)
    return kwargs


@pytest.mark.parametrize("backend", sorted(available()))
def test_defaults_are_the_mdea_row(backend: str) -> None:
    result = _run(backend)
    assert result.amine_name == "MDEA"
    assert result.typical_concentration == pytest.approx(0.45)
    _close(result.reboiler_temperature, 393.15, "reboiler T")
    assert result.max_rich_loading == pytest.approx(0.55)
    _close(result.amine_loss, 4.590906673793517e-05, "amine loss")
    assert result.is_applicable is False
    assert result.co2_fraction is None
    assert result.amine_circulation_rate is None
    assert result.specific_reboiler_duty is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_circulation_and_name_fallback(backend: str) -> None:
    result = _run(backend, **_circulation())
    assert result.is_applicable is True
    assert result.co2_fraction == pytest.approx(0.20)
    _close(
        result.amine_circulation_rate.to("kg/s"),
        101.86611881527125,
        "circulation",
    )

    no_co2 = _run(
        backend,
        **_circulation(feed_components=["nitrogen", "oxygen"]),
    )
    assert no_co2.is_applicable is False
    assert no_co2.co2_fraction == pytest.approx(0.15)
    _close(
        no_co2.amine_circulation_rate.to("kg/s"),
        76.3995891114535,
        "fallback circulation",
    )

    named = _run(
        backend,
        **_circulation(
            feed_components=["nitrogen", "carbon dioxide"],
            feed_z=[0.75, 0.25],
        ),
    )
    assert named.is_applicable is True
    assert named.co2_fraction == pytest.approx(0.25)
    _close(
        named.amine_circulation_rate.to("kg/s"),
        127.33264851908918,
        "name-match circulation",
    )

    first = _run(
        backend,
        **_circulation(
            feed_components=["carbon dioxide", "co2"],
            feed_z=[0.30, 0.10],
        ),
    )
    assert first.co2_fraction == pytest.approx(0.30)


@pytest.mark.parametrize("backend", sorted(available()))
def test_negative_flow_and_zero_concentration(backend: str) -> None:
    negative = _run(
        backend,
        **_circulation(gas_flow_rate=_q(-27.77777777777778, "kg/s")),
    )
    _close(
        negative.amine_circulation_rate.to("kg/s"),
        -101.86611881527125,
        "negative circulation",
    )
    with pytest.raises(OutOfRangeError) as caught:
        _run(backend, **_circulation(amine_mass_fraction=0.0))
    assert caught.value.field() == "amine_mass_fraction"


@pytest.mark.parametrize("backend", sorted(available()))
@pytest.mark.parametrize("value", [float("nan"), float("inf")])
def test_non_finite_amine_mass_fraction_is_invalid_input(backend: str, value: float) -> None:
    with pytest.raises(InvalidInputError) as caught:
        _run(backend, **_circulation(amine_mass_fraction=value))
    assert caught.value.field() == "amine_mass_fraction"


@pytest.mark.parametrize("backend", sorted(available()))
def test_specific_duty_floor_and_units(backend: str) -> None:
    typical = _run(backend, rich_loading=0.50, lean_loading=0.20)
    _close(
        typical.specific_reboiler_duty.to("J/kg"),
        3.2666666666666666e6,
        "typical duty",
    )
    for rich, lean in [(0.25, 0.22), (0.18, 0.20)]:
        result = _run(backend, rich_loading=rich, lean_loading=lean)
        _close(
            result.specific_reboiler_duty.to("J/kg"),
            9799999.999999998,
            "floored duty",
        )


@pytest.mark.parametrize("backend", sorted(available()))
def test_amine_rows_and_parse_fallback(backend: str) -> None:
    for label, name, typical, temp, max_rich, loss in [
        ("MEA", "MEA", 0.30, 391.15, 0.45, 6.356640009867946e-05),
        ("DEA", "DEA", 0.35, 388.15, 0.50, 5.297200008223288e-05),
        ("MDEA", "MDEA", 0.45, 393.15, 0.55, 4.590906673793517e-05),
        ("  mdea+pz  ", "MDEA+PZ", 0.40, 391.15, 0.60, 4.590906673793517e-05),
    ]:
        result = _run(backend, amine_type=label)
        assert result.amine_name == name
        assert result.typical_concentration == pytest.approx(typical)
        _close(result.reboiler_temperature, temp, "reboiler T")
        assert result.max_rich_loading == pytest.approx(max_rich)
        _close(result.amine_loss, loss, "loss")
    for label in ("", "unknown", "MDEA-PZ"):
        assert _run(backend, amine_type=label).amine_name == "MDEA"


@pytest.mark.parametrize("backend", sorted(available()))
def test_partial_groups_and_bad_inputs_are_refused(backend: str) -> None:
    refused: list[dict[str, Any]] = [
        {"feed_components": ["nitrogen", "co2"]},
        {"feed_z": [0.80, 0.20]},
        {"feed_components": ["nitrogen", "co2"], "feed_z": [0.20]},
        {"feed_components": ["nitrogen", "co2"], "feed_z": [0.80, -0.20]},
        {"feed_components": ["nitrogen", "co2"], "feed_z": [0.0, 0.0]},
        _circulation(feed_components=None, feed_z=None),
        {
            "feed_components": ["nitrogen", "co2"],
            "feed_z": [0.80, 0.20],
            "gas_flow_rate": _q(1.0, "kg/s"),
        },
        {"rich_loading": 0.50},
        {"lean_loading": 0.20},
        _circulation(gas_flow_rate=_q(float("nan"), "kg/s")),
    ]
    for kwargs in refused:
        with pytest.raises(AzothError):
            _run(backend, **kwargs)
