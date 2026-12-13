"""`eos.amine_system`: the slate and the screening values the capture pins."""

from __future__ import annotations

import inspect
from pathlib import Path
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import amine_system

MODEL_ID = "eos.amine_system"
SPEC = _models_gen.model(MODEL_ID)
CAPTURE = (
    Path(__file__).resolve().parents[3]
    / "validation"
    / "neqsim"
    / "captures"
    / "amine_system_probe.tsv"
)


def _capture() -> dict[str, list[str]]:
    rows: dict[str, list[str]] = {}
    for line in CAPTURE.read_text(encoding="utf-8").splitlines():
        if line:
            key, *value = line.split("\t")
            rows[key] = value
    return rows


ROWS = _capture()


def _case(case_id: str) -> dict[str, Any]:
    return next(case for case in SPEC["cases"] if case["id"] == case_id)


def _scenario(case: dict[str, Any]) -> str:
    return str(case["source"]).rsplit(", ", 1)[1]


def _slate(case: dict[str, Any]) -> tuple[list[str], list[float]]:
    scenario = _scenario(case)
    count = int(float(ROWS[f"{scenario}.system.component_count"][0]))
    names = [ROWS[f"{scenario}.system.component.{i}.name"][0] for i in range(count)]
    moles = [float(ROWS[f"{scenario}.system.component.{i}.moles"][0]) for i in range(count)]
    return names, moles


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(amine_system).parameters)
    assert accepted == declared, sorted(declared - accepted)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_slate_is_the_capture_slate(backend: str) -> None:
    for case in SPEC["cases"]:
        result = _run(case, backend)
        names, moles = _slate(case)
        assert list(result.components) == names, case["id"]
        assert len(result.component_moles) == len(moles), case["id"]
        for name, expected, actual in zip(names, moles, result.component_moles, strict=True):
            assert actual.magnitude == pytest.approx(expected, rel=1e-12, abs=1e-30), (
                f"{case['id']}: {name}"
            )
        expected_total = float(ROWS[f"{_scenario(case)}.system.total_moles"][0])
        assert result.total_moles.magnitude == pytest.approx(expected_total, rel=1e-12)


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_flags_and_the_absent_partial_pressure_match_the_case(backend: str) -> None:
    for case in SPEC["cases"]:
        result = _run(case, backend)
        expected = case["expected"]
        assert result.has_h2s is expected["has_h2s"], case["id"]
        if "co2_partial_pressure" in expected:
            assert result.co2_partial_pressure is not None, case["id"]
            assert result.co2_partial_pressure.magnitude == pytest.approx(
                expected["co2_partial_pressure"], rel=1e-12
            ), case["id"]
        else:
            assert result.co2_partial_pressure is None, case["id"]


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_activated_blend_maps_to_mdea_for_kent_eisenberg(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        blend = amine_system("amdea", amine_mass_fraction=0.45, co2_loading=0.3)
        plain = amine_system("mdea", amine_mass_fraction=0.45, co2_loading=0.3)
    assert blend.ke_amine_type.value == "mdea"
    assert blend.co2_partial_pressure is not None
    assert plain.co2_partial_pressure is not None
    assert blend.co2_partial_pressure.magnitude == pytest.approx(
        plain.co2_partial_pressure.magnitude, rel=1e-12
    )
    # The heats stay AMDEA's own, so the blend is not the MDEA answer there.
    assert blend.heat_of_absorption_co2.magnitude != pytest.approx(
        plain.heat_of_absorption_co2.magnitude, rel=1e-12
    )


@pytest.mark.parametrize("backend", sorted(available()))
def test_piperazine_is_computed_for_every_amine_and_read_for_amdea(backend: str) -> None:
    with use_backend(backend):  # type: ignore[arg-type]
        mdea = amine_system("mdea", amine_mass_fraction=0.3, piperazine_mass_fraction=0.05)
        amdea = amine_system("amdea", amine_mass_fraction=0.3, piperazine_mass_fraction=0.05)
    assert mdea.piperazine_mol_fraction > 0.0
    assert "Piperazine" not in mdea.components
    assert amdea.piperazine_mol_fraction == pytest.approx(mdea.piperazine_mol_fraction, rel=1e-12)
    assert "Piperazine" in amdea.components


def test_the_refusals() -> None:
    with pytest.raises(InvalidInputError, match="amine_type"):
        amine_system("tea")
    with pytest.raises(OutOfRangeError):
        amine_system("mea", temperature=0.0 * ureg.kelvin)
    with pytest.raises(OutOfRangeError):
        amine_system("mea", pressure=0.0 * ureg.pascal)
    with pytest.raises(OutOfRangeError):
        amine_system("mea", co2_loading=-0.1)
    with pytest.raises(InvalidInputError):
        amine_system("mea", amine_mass_fraction=float("nan"))
