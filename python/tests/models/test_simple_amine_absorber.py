"""`process.simple_amine_absorber`: both backends on the capture states and edge branches."""

from __future__ import annotations

from typing import Any

import pytest

from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError
from azoth.core.warnings import WarningCode

MODEL_ID = "process.simple_amine_absorber"
SPEC = _models_gen.model(MODEL_ID)


def _q(value: float, unit: str) -> Any:
    return ureg.Quantity(value, unit)


def _run(backend: str, **kwargs: Any) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**kwargs)


def _close(actual: Any, expected: float, context: str, rel: float = 1e-12) -> None:
    assert actual.magnitude == pytest.approx(expected, rel=rel), context


@pytest.mark.parametrize("backend", sorted(available()))
def test_defaults_and_absent_streams_are_the_class_state(backend: str) -> None:
    result = _run(backend)
    assert result.rich_amine_loading == 0.0
    assert result.required_circulation_rate.magnitude == 0.0
    assert result.required_packing_height.magnitude == 0.0
    assert result.number_of_packing_sections == 1
    assert result.calculated_demister_k_factor.magnitude == 0.0
    assert result.demister_within_limit is True
    assert result.amine_temperature_adequate is False
    assert result.effective_gas_capacity is None
    assert result.check_foaming_margin is True
    assert result.check_packing_height is None
    assert result.check_approach_to_equilibrium is True
    assert result.check_demister_kfactor is None
    assert result.check_amine_temperature is False
    assert result.sweet_gas_n is None
    assert result.rich_amine_n is None
    assert all(w.code == WarningCode.RANGE_CHECK_SKIPPED for w in result.warnings)

    # A component list alone is an absent stream, not a partial group.
    absent = _run(
        backend,
        sour_gas_components=["methane", "co2"],
        lean_amine_components=["mdea", "water"],
    )
    assert absent.sweet_gas_n is None
    assert absent.rich_amine_n is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_missing_acid_components_warn_in_order(backend: str) -> None:
    result = _run(
        backend,
        sour_gas_components=["methane", "co2", "h2s"],
        sour_gas_n=_q(25.0, "mol/s"),
        sour_gas_z=[0.85, 0.10, 0.05],
        sour_gas_p=_q(6.0e6, "Pa"),
        sour_gas_t=_q(308.15, "K"),
        lean_amine_components=["mea", "water"],
        lean_amine_n=_q(50.0, "mol/s"),
        lean_amine_z=[0.50, 0.50],
        lean_amine_p=_q(6.0e6, "Pa"),
        lean_amine_t=_q(315.15, "K"),
        co2_removal_efficiency=0.95,
        h2s_removal_efficiency=0.99,
    )
    manual = [w for w in result.warnings if w.code == WarningCode.OUT_OF_VALID_RANGE]
    assert len(manual) == 2
    assert "CO2" in manual[0].message
    assert manual[0].field is None
    assert "H2S" in manual[1].message
    assert manual[1].field is None
    assert result.rich_amine_z == pytest.approx((0.5, 0.5))
    _close(result.rich_amine_h, -52135.77070523931, "rich h", rel=2e-4)
    _close(result.sweet_gas_n, 21.3875, "sweet n")


@pytest.mark.parametrize("backend", sorted(available()))
def test_stream_branches(backend: str) -> None:
    lean_only = _run(
        backend,
        lean_amine_components=["mdea", "water", "co2"],
        lean_amine_n=_q(50.0, "mol/s"),
        lean_amine_z=[0.50, 0.495, 0.005],
        lean_amine_p=_q(6.0e6, "Pa"),
        lean_amine_t=_q(315.15, "K"),
    )
    assert lean_only.sweet_gas_n is None
    _close(lean_only.rich_amine_n, 50.0, "lean n", rel=1e-9)
    assert len(lean_only.rich_amine_z) == 3
    _close(lean_only.rich_amine_h, -63669.15245031292, "rich h", rel=2e-4)

    gas_only = _run(
        backend,
        sour_gas_components=["methane", "co2"],
        sour_gas_n=_q(20.0, "mol/s"),
        sour_gas_z=[0.90, 0.10],
        sour_gas_p=_q(7.0e6, "Pa"),
        sour_gas_t=_q(313.15, "K"),
        co2_removal_efficiency=0.90,
    )
    assert gas_only.rich_amine_n is None
    _close(gas_only.sweet_gas_n, 18.2, "sweet n")

    zero_sweet = _run(
        backend,
        sour_gas_components=["co2"],
        sour_gas_n=_q(10.0, "mol/s"),
        sour_gas_z=[1.0],
        sour_gas_p=_q(3.0e6, "Pa"),
        sour_gas_t=_q(313.15, "K"),
        co2_removal_efficiency=1.0,
    )
    assert zero_sweet.sweet_gas_n is None
    assert zero_sweet.rich_amine_n is None


@pytest.mark.parametrize("backend", sorted(available()))
def test_clamps_and_negative_circulation_flow(backend: str) -> None:
    clamped = _run(
        backend,
        amine_concentration_wt_pct=5.0,
        foaming_design_margin=2.0,
        approach_to_equilibrium=0.0,
        lean_amine_loading=-1.0,
        equilibrium_loading=1.0,
        acid_gas_mol_flow=_q(10.0, "mol/s"),
        amine_solution_density=_q(1050.0, "kg/m**3"),
        amine_molar_mass=_q(0.119, "kg/mol"),
        design_gas_flow=_q(100.0, "m**3/s"),
    )
    assert clamped.rich_amine_loading == pytest.approx(0.1)
    _close(
        clamped.required_circulation_rate.to("m**3/h"),
        408.0,
        "clamped concentration rate",
        rel=1e-9,
    )
    _close(clamped.effective_gas_capacity, 150.0, "clamped foaming capacity")

    negative = _run(
        backend,
        equilibrium_loading=0.50,
        lean_amine_loading=0.01,
        approach_to_equilibrium=0.70,
        acid_gas_mol_flow=_q(-10.0, "mol/s"),
        amine_solution_density=_q(1050.0, "kg/m**3"),
        amine_molar_mass=_q(0.119, "kg/mol"),
    )
    _close(
        negative.required_circulation_rate.to("m**3/h"),
        -23.79008746355685,
        "negative circulation rate",
        rel=1e-10,
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_partial_groups_and_bad_inputs_are_refused(backend: str) -> None:
    refused = [
        {"acid_gas_mol_flow": _q(10.0, "mol/s")},
        {"htu": _q(1.0, "m")},
        {"gas_velocity": _q(2.0, "m/s")},
        {"gas_feed_temperature": _q(303.15, "K")},
        {
            "sour_gas_components": ["methane", "co2"],
            "sour_gas_n": _q(10.0, "mol/s"),
            "sour_gas_p": _q(1.0e5, "Pa"),
            "sour_gas_t": _q(300.0, "K"),
        },
        {
            "sour_gas_components": ["methane", "co2"],
            "sour_gas_n": _q(10.0, "mol/s"),
            "sour_gas_z": [1.0],
            "sour_gas_p": _q(1.0e5, "Pa"),
            "sour_gas_t": _q(300.0, "K"),
        },
        {"max_packing_height_per_section": _q(0.0, "m")},
        {
            "gas_velocity": _q(2.0, "m/s"),
            "gas_density": _q(50.0, "kg/m**3"),
            "liquid_density": _q(-1.0, "kg/m**3"),
        },
        {"equilibrium_loading": float("nan")},
    ]
    for kwargs in refused:
        with pytest.raises(AzothError):
            _run(backend, **kwargs)
