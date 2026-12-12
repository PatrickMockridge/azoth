"""`eos.mercury_fluid_converter`: the converted slate the capture pins."""

from __future__ import annotations

import inspect
from dataclasses import asdict
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError
from azoth.eos import mercury_fluid_converter, mercury_phase_equilibrium, umr_pru_mc_flash

MODEL_ID = "eos.mercury_fluid_converter"
SPEC = _models_gen.model(MODEL_ID)

Q = ureg.Quantity


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(mercury_fluid_converter).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_e300_slate(backend: str) -> None:
    result = _run(_case("the_e300_slate_at_100_ug_sm3"), backend)
    assert result.source_component_count == 22
    assert result.converted_component_count == 23
    assert result.converted_moles.magnitude == pytest.approx(0.99999901178703810, rel=1e-12)
    assert result.mercury_moles.magnitude == pytest.approx(1.1787038175365022e-08, rel=1e-12)
    assert result.mercury_mole_fraction == pytest.approx(1.1787049823480439e-08, rel=1e-12)
    assert result.mercury_replaced
    assert not result.mercury_removed
    assert sum(row.pseudo_component for row in result.converted) == 12
    c7 = next(row for row in result.converted if row.name == "C7_PC")
    assert c7.moles.magnitude == pytest.approx(0.022521, rel=1e-12)
    assert c7.critical_temperature.magnitude == pytest.approx(527.669, rel=1e-12)
    assert c7.critical_pressure.magnitude == pytest.approx(30.725e5, rel=1e-12)
    assert c7.parachor == pytest.approx(272.942, rel=1e-12)
    assert c7.rackett_z == pytest.approx(0.2623299475, rel=1e-12)
    assert c7.volume_correction == pytest.approx(0.056615, rel=1e-12)


@pytest.mark.parametrize("backend", sorted(available()))
@pytest.mark.parametrize(
    "case_id, expected",
    [
        ("round_trip_50_ug_sm3", 5.8935249117402196e-09),
        ("round_trip_50_ug_nm3", 5.5867326161203840e-09),
        ("round_trip_20_ug_kg", 1.7393519759291914e-09),
        ("round_trip_3_ppb", 3.0000000000000000e-09),
        ("round_trip_mole_fraction", 2.0000000000000000e-08),
    ],
)
def test_the_content_units(backend: str, case_id: str, expected: float) -> None:
    result = _run(_case(case_id), backend)
    assert result.converted_component_count == 3
    assert result.mercury_mole_fraction == pytest.approx(expected, rel=1e-9)


@pytest.mark.parametrize("backend", sorted(available()))
def test_keep_replace_and_remove(backend: str) -> None:
    kept = _run(_case("keep_the_source_mercury"), backend)
    assert kept.converted_component_count == 3
    assert kept.mercury_moles.magnitude == pytest.approx(1e-7, rel=1e-12)
    assert not kept.mercury_replaced and not kept.mercury_removed

    replaced = _run(_case("replace_the_source_mercury"), backend)
    assert replaced.mercury_mole_fraction == pytest.approx(5e-9, rel=1e-12)
    assert replaced.mercury_replaced

    removed = _run(_case("remove_the_source_mercury"), backend)
    assert removed.converted_component_count == 2
    assert removed.mercury_moles.magnitude == 0.0
    assert removed.mercury_removed


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_converted_slate_flashes_to_the_capture(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        converted = mercury_fluid_converter(
            **h.model_kwargs(SPEC, _case("the_e300_slate_at_100_ug_sm3")["inputs"])
        ).converted
        records = [asdict(row) for row in converted]
        total = sum(row["moles"].magnitude for row in records)
        z = [row["moles"].magnitude / total for row in records]
        at_60_bar = umr_pru_mc_flash(Q(333.15, "K"), Q(60.0e5, "Pa"), z, component_records=records)
        gas = max(range(at_60_bar.phase_count), key=lambda i: at_60_bar.z_factor[i])
        assert at_60_bar.phase_fractions[gas] == pytest.approx(0.5585891792801049, rel=1e-9)
        at_1_bar = umr_pru_mc_flash(
            Q(288.15, "K"), Q(1.01325e5, "Pa"), z, component_records=records
        )
        gas = max(range(at_1_bar.phase_count), key=lambda i: at_1_bar.z_factor[i])
        assert at_1_bar.phase_fractions[gas] == pytest.approx(0.6864445067305973, rel=1e-9)


@pytest.mark.parametrize("backend", sorted(available()))
def test_a_converted_content_reads_back_in_the_phase_equilibrium(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        converted = mercury_fluid_converter(
            **h.model_kwargs(SPEC, _case("round_trip_50_ug_sm3")["inputs"])
        ).converted
        names = [row.name for row in converted]
        total = sum(row.moles.magnitude for row in converted)
        z = [row.moles.magnitude / total for row in converted]
        equilibrium = mercury_phase_equilibrium(
            names, "umr_pru_mc", Q(293.15, "K"), Q(50.0e5, "Pa"), z
        )
        assert equilibrium.phase_count == 1
        assert equilibrium.phase_mercury_ug_sm3[0] == pytest.approx(50.0, rel=1e-9)


def test_invalid_contents_are_refused() -> None:
    records = [{"name": "methane", "pseudo_component": False, "moles": 1.0}]
    with pytest.raises((InvalidInputError, TypeError)):
        mercury_fluid_converter(records, -1.0, "ppb")
    with pytest.raises((InvalidInputError, TypeError)):
        mercury_fluid_converter(records, 1.0, "mg/l")
