"""`eos.reservoir_mercury_estimator` and its saturation-temperature inversion."""

from __future__ import annotations

import inspect

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import (
    mercury_phase_equilibrium,
    reservoir_mercury_estimator,
    reservoir_mercury_saturation_temperature,
)

MODEL_ID = "eos.reservoir_mercury_estimator"
SATURATION_ID = "eos.reservoir_mercury_saturation_temperature"
SPEC = _models_gen.model(MODEL_ID)
SATURATION_SPEC = _models_gen.model(SATURATION_ID)

Q = ureg.Quantity

NAMES = ["nitrogen", "CO2", "methane", "ethane", "propane", "n-butane", "n-hexane"]
Z = [0.005, 0.02, 0.78, 0.08, 0.04, 0.025, 0.05]
ONE_UG_SM3 = 1.1787637442495520e-10


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(reservoir_mercury_estimator).parameters)
    assert accepted == declared, sorted(declared - accepted)
    declared = set(SATURATION_SPEC["inputs"])
    accepted = set(inspect.signature(reservoir_mercury_saturation_temperature).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_warm_reservoir_matches_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(NAMES, "srk", Q(383.15, "K"), Q(35.0e6, "Pa"), Z)
    assert result.sulfide_limit == pytest.approx(5.4081001784264430e-06, rel=1e-10)
    assert result.liquid_limit == pytest.approx(1.0809889461828960e-05, rel=1e-10)
    assert result.limit == pytest.approx(5.4081001784264430e-06, rel=1e-10)
    assert result.controlling_phase == "cinnabar"
    assert not result.has_measured
    assert result.measured is None
    assert result.sulfide_saturation_index is None
    assert result.apparent_hgs_activity is None
    assert result.sulfide_limit_ug_sm3 == pytest.approx(45879.424140835410, rel=1e-10)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_hot_reservoir_is_liquid_controlled(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(NAMES, "srk", Q(443.15, "K"), Q(80.0e6, "Pa"), Z)
    assert result.controlling_phase == "liquid_mercury"
    assert result.limit == result.liquid_limit
    assert any("liquid mercury" in str(warning) for warning in result.warnings)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_hgs_activity_scales_the_sulfide_limit_exactly(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        pure = reservoir_mercury_estimator(NAMES, "srk", Q(363.15, "K"), Q(28.0e6, "Pa"), Z)
        trace = reservoir_mercury_estimator(
            NAMES,
            "srk",
            Q(363.15, "K"),
            Q(28.0e6, "Pa"),
            Z,
            mercury_sulfide_activity=0.003,
        )
    assert trace.sulfide_limit == pytest.approx(0.003 * pure.sulfide_limit, rel=1e-12)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_fluid_h2s_basis(backend: str) -> None:
    total = 1.0 + 1.0e-6
    z = [value / total for value in Z] + [1.0e-6 / total]
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(
            [*NAMES, "H2S"],
            "srk",
            Q(393.15, "K"),
            Q(40.0e6, "Pa"),
            z,
            hydrogen_sulfide_basis="fluid",
        )
    assert result.sulfide_limit == pytest.approx(2.8145529345649120e-05, rel=1e-10)
    assert result.h2s_ppm == pytest.approx(0.99999900000100010, rel=1e-10)


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_measured_content_reports_its_indices(backend: str) -> None:
    mercury = 10.0 * ONE_UG_SM3
    total = 1.0 + mercury
    z = [value / total for value in Z] + [mercury / total]
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(
            [*NAMES, "mercury"], "srk", Q(393.15, "K"), Q(40.0e6, "Pa"), z
        )
    assert result.has_measured
    assert result.measured == pytest.approx(1.1787637428600680e-09, rel=1e-8)
    assert result.sulfide_saturation_index == pytest.approx(-3.9358233429382710, rel=1e-8)
    assert result.liquid_saturation_index == pytest.approx(-4.1316974864511860, rel=1e-8)
    assert result.apparent_hgs_activity == pytest.approx(0.00011592488054851805, rel=1e-8)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_documentation_example_matches_the_capture(backend: str) -> None:
    z = [
        0.0049999999994106480,
        0.019999999997642590,
        0.77999999990806100,
        0.079999999990570360,
        0.039999999995285180,
        0.024999999997053237,
        0.049999999994106474,
        1.1787049823480440e-10,
    ]
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(
            [*NAMES, "mercury"], "umr_pru_mc", Q(383.15, "K"), Q(35.0e6, "Pa"), z
        )
    assert result.sulfide_limit == pytest.approx(4.4362203694926535e-06, rel=1e-10)
    assert result.liquid_limit == pytest.approx(6.8598210621215400e-06, rel=1e-10)
    assert result.h2s_ppm == pytest.approx(1.8909075097442110, rel=1e-10)
    assert result.sulfide_saturation_index == pytest.approx(-4.5756079923312740, rel=1e-8)
    assert result.sulfide_limit_ug_sm3 == pytest.approx(37634.516595324436, rel=1e-10)
    assert result.liquid_limit_ug_sm3 == pytest.approx(58195.046255759890, rel=1e-10)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_cool_reservoir_is_inside_the_class_s_band(backend: str) -> None:
    # NeqSim's TPflash stops on an iterate deviation rather than a fugacity residual; at
    # this two-phase state its split is about 1e-4 from the port's equilibrium
    # (equinor/neqsim#5826). The case is held to the class's own bands here instead of
    # its last digits.
    with use_backend(backend):  # type: ignore[arg-type]
        result = reservoir_mercury_estimator(NAMES, "srk", Q(323.15, "K"), Q(15.0e6, "Pa"), Z)
    assert 100.0 < result.sulfide_limit_ug_sm3 < 1000.0
    assert result.controlling_phase == "cinnabar"
    assert 0.3 < result.sulfide_limit_log10_uncertainty < 0.8
    assert 0.01 < result.h2s_ppm < 1.0


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_liquid_limit_agrees_with_the_phase_equilibrium(backend: str) -> None:
    mercury = 1.0e6 / (0.20059 * 1.0e9 * 42.29255785)
    total = 1.0 + mercury
    z = [value / total for value in Z] + [mercury / total]
    names = [*NAMES, "mercury"]
    with use_backend(backend):  # type: ignore[arg-type]
        estimate = reservoir_mercury_estimator(
            names, "umr_pru_mc", Q(373.15, "K"), Q(30.0e6, "Pa"), z
        )
        equilibrium = mercury_phase_equilibrium(
            names, "umr_pru_mc", Q(373.15, "K"), Q(30.0e6, "Pa"), z
        )
    gas = equilibrium.phase_kinds.index("gas")
    dissolved = equilibrium.phase_mercury_ug_sm3[gas]
    assert estimate.liquid_limit_ug_sm3 == pytest.approx(dissolved, rel=0.15)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_saturation_temperature_inverts_the_sulfide_limit(backend: str) -> None:
    limit = 1.0168341233413823e-05
    with use_backend(backend):  # type: ignore[arg-type]
        at_limit = reservoir_mercury_saturation_temperature(
            NAMES, "srk", Q(393.15, "K"), Q(40.0e6, "Pa"), Z, limit
        )
        colder = reservoir_mercury_saturation_temperature(
            NAMES, "srk", Q(393.15, "K"), Q(40.0e6, "Pa"), Z, limit / 100.0
        )
        custom = reservoir_mercury_saturation_temperature(
            NAMES,
            "srk",
            Q(393.15, "K"),
            Q(40.0e6, "Pa"),
            Z,
            limit,
            low_temperature=Q(350.0, "K"),
            high_temperature=Q(450.0, "K"),
        )
        outside = reservoir_mercury_saturation_temperature(
            NAMES, "srk", Q(393.15, "K"), Q(40.0e6, "Pa"), Z, 0.5
        )
    assert at_limit.temperature is not None
    assert at_limit.temperature.magnitude == pytest.approx(393.14679565429685, rel=1e-9)
    assert colder.temperature is not None
    assert colder.temperature.magnitude == pytest.approx(330.80365600585935, rel=1e-9)
    assert custom.temperature is not None
    assert custom.temperature.magnitude == pytest.approx(393.14880371093750, rel=1e-9)
    assert outside.temperature is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_refusals_are_the_class_s(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        with pytest.raises(InvalidInputError):
            reservoir_mercury_estimator(
                ["methane", "ethane"], "srk", Q(373.15, "K"), Q(30.0e6, "Pa"), [0.9, 0.1]
            )
        with pytest.raises(InvalidInputError):
            reservoir_mercury_estimator(
                NAMES,
                "srk",
                Q(393.15, "K"),
                Q(40.0e6, "Pa"),
                Z,
                hydrogen_sulfide_basis="fluid",
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            reservoir_mercury_estimator(
                NAMES,
                "srk",
                Q(393.15, "K"),
                Q(40.0e6, "Pa"),
                Z,
                mercury_sulfide_activity=0.0,
            )
        with pytest.raises((InvalidInputError, OutOfRangeError)):
            reservoir_mercury_saturation_temperature(
                NAMES, "srk", Q(393.15, "K"), Q(40.0e6, "Pa"), Z, 0.0
            )
