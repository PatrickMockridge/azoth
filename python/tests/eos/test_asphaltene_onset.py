"""The asphaltene onset and Flory-Huggins models, on both backends."""

from __future__ import annotations

from typing import Any, Literal

import pytest

from azoth import ureg, use_backend
from azoth.core.errors import InvalidInputError, OutOfRangeError
from azoth.eos import (
    asphaltene_onset_temperature,
    flory_huggins_asphaltene,
    flory_huggins_asphaltene_onset,
)

Q = ureg.Quantity

#: The live oil `AsphalteneOnsetPinProbe` builds: light ends, a C7+ tail and asphaltene.
NAMES = ["methane", "ethane", "propane", "n-butane", "n-heptane", "nC10", "asphaltene"]
RICH = [0.30, 0.05, 0.05, 0.03, 0.05, 0.50, 0.02]
LEAN = [
    0.3060612244897959,
    0.05101020408163266,
    0.05101020408163266,
    0.030606122448979593,
    0.05101020408163266,
    0.5101020408163266,
    0.0002,
]

#: The Flory-Huggins oil and the model's defaults.
OIL = ["methane", "n-butane", "nC10"]
OIL_Z = [0.30, 0.10, 0.60]
DEFAULTS: dict[str, Any] = {
    "asphalt_molar_volume": Q(6.82e-4, "m**3/mol"),
    "asphaltene_solubility_parameter": 21.0,
    "asphaltene_molar_mass": Q(0.750, "kg/mol"),
    "asphaltene_density": Q(1100.0, "kg/m**3"),
    "asphaltene_mass_fraction": 0.05,
    "delta_rho_coefficient_a": 0.017347,
    "delta_rho_coefficient_b": 2.904,
    "reference_temperature": Q(298.15, "K"),
    "temperature_coefficient": 0.0,
    "solubility_parameter_method": "density_correlation",
    "live_oil_basis": True,
    "number_of_asphaltene_fractions": 1.0,
    "distribution_shape": 2.5,
}


def call(backend: Literal["python", "rust"], fn: Any, **kwargs: Any) -> Any:
    with use_backend(backend):
        return fn(**kwargs)


def onset(backend: Literal["python", "rust"], z: list[float], start: float, pressure: float) -> Any:
    return call(
        backend,
        asphaltene_onset_temperature,
        components=NAMES,
        start_temperature=Q(start, "K"),
        pressure=Q(pressure, "Pa"),
        z=z,
        min_temperature=Q(273.15, "K"),
        max_temperature=Q(543.15, "K"),
        eos="srk",
    )


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_rich_oil_dissolves_at_439_kelvin(backend: Literal["python", "rust"]) -> None:
    result = onset(backend, RICH, 543.15, 6.0e6)
    assert result.onset_found
    assert abs(result.onset_temperature.to("K").magnitude / 439.24375 - 1.0) <= 1e-9


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_lean_oil_precipitates_at_321_kelvin(backend: Literal["python", "rust"]) -> None:
    result = onset(backend, LEAN, 333.15, 6.0e6)
    assert result.onset_found
    assert abs(result.onset_temperature.to("K").magnitude / 320.80625 - 1.0) <= 1e-9


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_a_scan_with_no_transition_reports_no_onset(backend: Literal["python", "rust"]) -> None:
    result = onset(backend, RICH, 333.15, 6.0e6)
    assert not result.onset_found
    assert result.onset_temperature is None


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_flory_huggins_state_at_100_bara(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        flory_huggins_asphaltene,
        components=OIL,
        T=Q(333.15, "K"),
        P=Q(1.0e7, "Pa"),
        z=OIL_Z,
        eos="srk",
        **DEFAULTS,
    )
    assert abs(result.oil_density.to("kg/m**3").magnitude / 656.630244307003 - 1.0) <= 1e-9
    assert abs(result.oil_molar_volume.to("m**3/mol").magnitude / 1.46195215392969e-4 - 1.0) <= 1e-9
    assert abs(result.liquid_solubility_parameter / 14.2945648479936 - 1.0) <= 1e-9
    assert abs(result.chi / 11.0710412909087 - 1.0) <= 1e-9
    assert abs(result.max_dissolved_volume_fraction / 0.000614503528941184 - 1.0) <= 1e-9
    assert abs(result.precipitated_mass_fraction / 0.0489709984669757 - 1.0) <= 1e-9


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_eos_solubility_parameter_at_60_bara(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        flory_huggins_asphaltene,
        components=OIL,
        T=Q(333.15, "K"),
        P=Q(6.0e6, "Pa"),
        z=OIL_Z,
        eos="srk",
        **{**DEFAULTS, "solubility_parameter_method": "eos"},
    )
    # The EOS route's departure enthalpy differs from NeqSim's at 1.4e-6 relative.
    assert abs(result.liquid_solubility_parameter / 13.2870738942630 - 1.0) <= 1e-5
    assert abs(result.precipitated_mass_fraction / 0.0509551749544629 - 1.0) <= 1e-5


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_calibrated_onset_brackets_both_crossings(backend: Literal["python", "rust"]) -> None:
    result = call(
        backend,
        flory_huggins_asphaltene_onset,
        components=OIL,
        T=Q(333.15, "K"),
        P=Q(8.5e6, "Pa"),
        z=OIL_Z,
        eos="srk",
        **{
            **DEFAULTS,
            "asphaltene_solubility_parameter": 19.8044225079925,
            "reference_temperature": Q(333.15, "K"),
        },
        start_pressure=Q(1.0e7, "Pa"),
        min_pressure=Q(1.0e5, "Pa"),
        pressure_step=Q(2.0e5, "Pa"),
        onset_detection_threshold=0.001,
        pressure_tolerance=Q(100.0, "Pa"),
    )
    assert result.onset_found
    assert abs(result.onset_pressure.to("Pa").magnitude / 9.707470703125e6 - 1.0) <= 1e-9
    assert abs(result.lower_onset_pressure.to("Pa").magnitude / 8.0e6 - 1.0) <= 1e-9


@pytest.mark.parametrize("backend", ["python", "rust"])
def test_the_refusals(backend: Literal["python", "rust"]) -> None:
    with pytest.raises(InvalidInputError):
        call(
            backend,
            asphaltene_onset_temperature,
            components=["methane"],
            start_temperature=Q(333.15, "K"),
            pressure=Q(6.0e6, "Pa"),
            z=[1.0],
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            asphaltene_onset_temperature,
            components=NAMES,
            start_temperature=Q(600.0, "K"),
            pressure=Q(6.0e6, "Pa"),
            z=RICH,
            min_temperature=Q(273.15, "K"),
            max_temperature=Q(543.15, "K"),
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            flory_huggins_asphaltene,
            components=OIL,
            T=Q(333.15, "K"),
            P=Q(1.0e7, "Pa"),
            z=[0.5],
            eos="srk",
            **DEFAULTS,
        )
    with pytest.raises(OutOfRangeError):
        call(
            backend,
            flory_huggins_asphaltene,
            components=OIL,
            T=Q(0.0, "K"),
            P=Q(1.0e7, "Pa"),
            z=OIL_Z,
            eos="srk",
            **DEFAULTS,
        )
    with pytest.raises(InvalidInputError):
        call(
            backend,
            flory_huggins_asphaltene_onset,
            components=OIL,
            T=Q(333.15, "K"),
            P=Q(1.0e7, "Pa"),
            z=OIL_Z,
            eos="srk",
            **DEFAULTS,
            start_pressure=Q(5.0e6, "Pa"),
            min_pressure=Q(1.0e7, "Pa"),
            pressure_step=Q(2.0e5, "Pa"),
            onset_detection_threshold=0.001,
            pressure_tolerance=Q(100.0, "Pa"),
        )
