"""`eos.amine_physical_properties`: the values the probe capture pins."""

from __future__ import annotations

import inspect
from pathlib import Path
from typing import Any

import pytest

import _helpers as h
from azoth import _models_gen, ureg
from azoth._dispatch import available, resolve, use_backend
from azoth.core.errors import AzothError, InvalidInputError, OutOfRangeError
from azoth.eos import amine_physical_properties

MODEL_ID = "eos.amine_physical_properties"
SPEC = _models_gen.model(MODEL_ID)
CAPTURE = (
    Path(__file__).resolve().parents[3]
    / "validation"
    / "neqsim"
    / "captures"
    / "amine_physical_properties_probe.tsv"
)


def _parse_capture() -> dict[str, dict[str, str]]:
    blocks: dict[str, dict[str, str]] = {}
    current: dict[str, str] | None = None
    for line in CAPTURE.read_text(encoding="utf-8").splitlines():
        if not line:
            continue
        if line.startswith("=== "):
            head = line[4:]
            kind, _, name = head.partition("=")
            current = blocks.setdefault(f"{kind}:{name}", {})
            continue
        assert current is not None, line
        key, *rest = line.split("\t")
        current[key] = rest[0] if rest else ""
    return blocks


BLOCKS = _parse_capture()


def _block(case: dict[str, Any]) -> tuple[dict[str, str], str]:
    case_id = str(case["id"])
    if case_id.startswith("cpa_amine_system_"):
        return BLOCKS[f"cpa_system:{case_id.removeprefix('cpa_amine_system_')}"], "phase1."
    return BLOCKS[f"scenario:{case_id}"], ""


def _f(block: dict[str, str], prefix: str, key: str) -> float:
    return float(block[prefix + key])


def _run(case: dict[str, Any], backend: str) -> Any:
    with use_backend(backend):  # type: ignore[arg-type]
        return resolve(MODEL_ID)(**h.model_kwargs(SPEC, case["inputs"]))


def _magnitude(value: Any, unit: str) -> float:
    return float(value.to(unit).magnitude)


def _close(actual: float, expected: float, context: str) -> None:
    assert actual == pytest.approx(expected, rel=1e-12, abs=0.0), context


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_case_inputs_are_the_capture_state(backend: str) -> None:
    for case in SPEC["cases"]:
        block, prefix = _block(case)
        n = int(_f(block, prefix, "number_of_components"))
        inputs = case["inputs"]
        assert inputs["components"] == [block[prefix + f"comp.{i}.name"] for i in range(n)], case[
            "id"
        ]
        assert inputs["T"] == pytest.approx(_f(block, prefix, "temperature_K")), case["id"]
        assert inputs["P"] == pytest.approx(_f(block, prefix, "pressure_bar") * 1.0e5), case["id"]
        assert inputs["molar_volume"] == pytest.approx(
            _f(block, prefix, "molar_volume_m3_per_mol")
        ), case["id"]
        assert inputs["z"] == [float(block[prefix + f"comp.{i}.x"]) for i in range(n)], case["id"]
        assert inputs["use_volume_correction"] is True, case["id"]


@pytest.mark.parametrize("backend", sorted(available()))
def test_every_case_matches_the_capture(backend: str) -> None:
    for case in SPEC["cases"]:
        block, prefix = _block(case)
        n = int(_f(block, prefix, "number_of_components"))
        result = _run(case, backend)
        cv = case["id"]
        if prefix:
            mu = _f(block, prefix, "viscosity_Pa_s")
            k = _f(block, prefix, "conductivity_W_per_mK")
            density = _f(block, prefix, "density_kg_per_m3")
            kinematic = _f(block, prefix, "kinematic_viscosity_m2_per_s")
            init = [_f(block, prefix, f"stored_d_effective.{i}") for i in range(n)]
            repeat = [_f(block, prefix, f"repeat_d_effective.{i}") for i in range(n)]
            matrix = [[_f(block, prefix, f"d_binary.{i}.{j}") for j in range(n)] for i in range(n)]
        else:
            mu = _f(block, "", "fresh_viscosity")
            k = _f(block, "", "fresh_conductivity")
            density = _f(block, "", "fresh_density")
            kinematic = _f(block, "", "fresh_kinematic_viscosity")
            init = [_f(block, "", f"init_d_effective.{i}") for i in range(n)]
            repeat = [_f(block, "", f"repeat_d_effective.{i}") for i in range(n)]
            matrix = [
                [_f(block, "", f"diffusion_matrix.{i}.{j}") for j in range(n)] for i in range(n)
            ]
        names = [block[prefix + f"comp.{i}.name"] for i in range(n)]
        mdea = next((i for i, name in enumerate(names) if name.upper() == "MDEA"), None)
        co2 = next(i for i, name in enumerate(names) if name.upper() == "CO2")
        d_co2 = init[co2]
        d_mdea = init[mdea] if mdea is not None else 0.0
        _close(_magnitude(result.mu, "Pa*s"), mu, f"{cv} mu")
        _close(_magnitude(result.k, "W/(m*K)"), k, f"{cv} k")
        _close(_magnitude(result.density, "kg/m**3"), density, f"{cv} density")
        _close(_magnitude(result.kinematic_viscosity, "m**2/s"), kinematic, f"{cv} kinematic")
        _close(_magnitude(result.d_co2, "m**2/s"), d_co2, f"{cv} d_co2")
        _close(_magnitude(result.d_mdea, "m**2/s"), d_mdea, f"{cv} d_mdea")
        assert len(result.d_effective) == n, cv
        for i, (value, expected) in enumerate(zip(result.d_effective, repeat, strict=True)):
            _close(_magnitude(value, "m**2/s"), expected, f"{cv} d_effective[{i}]")
        assert len(result.d_binary) == n, cv
        for i, row in enumerate(result.d_binary):
            assert len(row) == n, cv
            for j, value in enumerate(row):
                _close(_magnitude(value, "m**2/s"), matrix[i][j], f"{cv} d_binary[{i}][{j}]")


@pytest.mark.parametrize("backend", sorted(available()))
def test_the_density_flag_off_is_the_phase_density(backend: str) -> None:
    case = next(c for c in SPEC["cases"] if c["id"] == "mdea_light_loading_313k_10bar")
    block, _ = _block(case)
    inputs = dict(case["inputs"])
    inputs["use_volume_correction"] = False
    with use_backend(backend):  # type: ignore[arg-type]
        result = resolve(MODEL_ID)(**h.model_kwargs(SPEC, inputs))
    _close(
        _magnitude(result.density, "kg/m**3"),
        _f(block, "", "phase_density_kg_per_m3"),
        "uncorrected density",
    )


def test_the_refusals() -> None:
    def call(backend: str, **overrides: Any) -> Any:
        kwargs: dict[str, Any] = {
            "components": ["MDEA", "MDEA+", "CO2", "water"],
            "T": ureg.Quantity(313.15, "K"),
            "P": ureg.Quantity(1.0e6, "Pa"),
            "z": [0.15, 0.05, 0.05, 0.75],
            "molar_volume": ureg.Quantity(4.8445e-5, "m**3/mol"),
            "volume_correction": [
                ureg.Quantity(value, "m**3/mol") for value in (2e-5, 0.0, 3e-6, 6e-6)
            ],
            "use_volume_correction": True,
        }
        kwargs.update(overrides)
        with use_backend(backend):  # type: ignore[arg-type]
            return resolve(MODEL_ID)(
                components=kwargs["components"],
                T=kwargs["T"],
                P=kwargs["P"],
                z=kwargs["z"],
                molar_volume=kwargs["molar_volume"],
                volume_correction=kwargs["volume_correction"],
                use_volume_correction=kwargs["use_volume_correction"],
            )

    for backend in sorted(available()):
        with pytest.raises(AzothError):
            call(backend, components=["not-a-substance", "CO2", "water"], z=[0.1, 0.1, 0.8])
        with pytest.raises(InvalidInputError):
            call(backend, components=["MDEA", "MDEA+", "water"], z=[0.15, 0.05, 0.8])
        with pytest.raises(InvalidInputError):
            call(backend, z=[0.15, 0.05, 0.05, 0.70])
        with pytest.raises(InvalidInputError):
            call(backend, volume_correction=[ureg.Quantity(0.0, "m**3/mol")])
        with pytest.raises(OutOfRangeError):
            call(backend, T=ureg.Quantity(0.0, "K"))
        with pytest.raises(OutOfRangeError):
            call(backend, P=ureg.Quantity(-1.0, "Pa"))
        with pytest.raises(OutOfRangeError):
            call(backend, molar_volume=ureg.Quantity(0.0, "m**3/mol"))
        with pytest.raises(OutOfRangeError):
            call(
                backend,
                volume_correction=[ureg.Quantity(1.0, "m**3/mol") for _ in range(4)],
            )


def test_the_public_wrapper_takes_every_declared_input() -> None:
    declared = set(SPEC["inputs"])
    accepted = set(inspect.signature(amine_physical_properties).parameters)
    assert accepted == declared, sorted(declared - accepted)
