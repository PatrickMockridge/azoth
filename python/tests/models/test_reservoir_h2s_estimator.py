"""`eos.reservoir_h2s_estimator` and its temperature inversion."""

from __future__ import annotations

import inspect

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import (
    reservoir_h2s_equilibration_temperature,
    reservoir_h2s_estimator,
)

MODEL_ID = "eos.reservoir_h2s_estimator"
INVERSION_ID = "eos.reservoir_h2s_equilibration_temperature"
SPEC = _models_gen.model(MODEL_ID)
INVERSION_SPEC = _models_gen.model(INVERSION_ID)

Q = ureg.Quantity


NAMES = ["nitrogen", "CO2", "methane", "ethane", "propane", "n-butane", "n-hexane"]


def feed(co2: float) -> list[float]:
    return [0.005, co2, 0.80 - co2, 0.08, 0.04, 0.025, 0.05]


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(reservoir_h2s_estimator).parameters)
    assert accepted == declared, sorted(declared - accepted)
    declared = set(INVERSION_SPEC["inputs"])
    accepted = set(inspect.signature(reservoir_h2s_equilibration_temperature).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_ncs_gas_at_100_c_matches_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_h2s_estimator(NAMES, "srk", Q(373.15, "K"), Q(32.0e6, "Pa"), feed(0.01))
    assert result.h2s_ppm == pytest.approx(0.96293413141729056, rel=1e-10)
    assert result.h2s_fugacity.magnitude == pytest.approx(14.628887886769228, rel=1e-10)
    assert result.siderite_stability_margin == pytest.approx(2.101253731493232, rel=1e-10)
    assert result.pyrite_stability_margin == pytest.approx(1.6917976221841329, rel=1e-10)
    assert result.buffer_consistent
    assert result.converged


@pytest.mark.parametrize("backend", sorted(available()))
def test_low_co2_flags_the_magnetite_field(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_h2s_estimator(
            NAMES, "srk", Q(423.15, "K"), Q(60.0e6, "Pa"), feed(1.0e-6)
        )
    assert result.siderite_stability_margin < 0.0
    assert result.pyrite_stability_margin < 0.0
    assert not result.buffer_consistent
    assert any("siderite-magnetite" in str(warning) for warning in result.warnings)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_iron_activity_scales_the_buffer(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        pure = reservoir_h2s_estimator(
            NAMES,
            "srk",
            Q(403.15, "K"),
            Q(45.0e6, "Pa"),
            feed(0.03),
            fe_carbonate_activity=1.0,
        )
        quarter = reservoir_h2s_estimator(
            NAMES,
            "srk",
            Q(403.15, "K"),
            Q(45.0e6, "Pa"),
            feed(0.03),
            fe_carbonate_activity=0.25,
        )
    assert quarter.h2s_ppm / pure.h2s_ppm == pytest.approx(2.0, rel=1e-4)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_equilibration_temperature_inverts_the_buffer(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        base = reservoir_h2s_estimator(NAMES, "srk", Q(413.15, "K"), Q(50.0e6, "Pa"), feed(0.03))
        inverted = reservoir_h2s_equilibration_temperature(
            NAMES, "srk", Q(413.15, "K"), Q(50.0e6, "Pa"), feed(0.03), base.h2s_ppm
        )
        doubled = reservoir_h2s_equilibration_temperature(
            NAMES, "srk", Q(413.15, "K"), Q(50.0e6, "Pa"), feed(0.03), 2.0 * base.h2s_ppm
        )
        outside = reservoir_h2s_equilibration_temperature(
            NAMES, "srk", Q(413.15, "K"), Q(50.0e6, "Pa"), feed(0.03), 1.0e6
        )
        custom = reservoir_h2s_equilibration_temperature(
            NAMES,
            "srk",
            Q(413.15, "K"),
            Q(50.0e6, "Pa"),
            feed(0.03),
            base.h2s_ppm,
            low_temperature=Q(350.0, "K"),
            high_temperature=Q(450.0, "K"),
        )
    assert inverted.temperature is not None
    assert inverted.temperature.magnitude == pytest.approx(413.15106811523435, rel=1e-9)
    assert doubled.temperature is not None
    assert doubled.temperature.magnitude == pytest.approx(434.15204467773435, rel=1e-9)
    assert custom.temperature is not None
    assert custom.temperature.magnitude == pytest.approx(413.15002441406250, rel=1e-9)
    assert outside.temperature is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_refusals_are_the_class_s(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        with pytest.raises(InvalidInputError):
            reservoir_h2s_estimator(
                ["methane", "ethane"], "srk", Q(373.15, "K"), Q(30.0e6, "Pa"), [0.9, 0.1]
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            reservoir_h2s_estimator(
                NAMES,
                "srk",
                Q(373.15, "K"),
                Q(30.0e6, "Pa"),
                feed(0.01),
                fe_carbonate_activity=0.0,
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            reservoir_h2s_equilibration_temperature(
                NAMES, "srk", Q(413.15, "K"), Q(50.0e6, "Pa"), feed(0.03), 0.0
            )
